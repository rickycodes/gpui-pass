use super::*;

impl PassApp {
    pub(crate) fn verify_device(&mut self, cx: &mut Context<Self>) {
        if self.state.device_verification.running() {
            return;
        }
        self.clear_message();
        self.state.verification_state_seen = VerificationState::Idle;
        self.state.verification_notification_until = None;
        if self.state.foreground_crypto_active() || self.state.card_probe_state.running() {
            self.state.device_verification.busy();
        } else if let Some(product_id) = self.state.yubikey_status.usb_product_id() {
            self.state
                .device_verification
                .start(self.state.card_refresh.generation(), product_id);
        } else {
            self.state.device_verification.unavailable();
        }
        cx.notify();
    }

    pub(crate) fn start_card_check(&mut self) {
        // A refresh request is not a physical card change. Coalesce requests
        // without making the running probe's result stale.
        if self.state.card_probe_state.gpg.check.is_some() {
            return;
        }
        if self.state.card_probe_state.yubikey.check.is_some()
            || self.state.foreground_card_active()
        {
            if !self.state.card_probe_state.gpg.refresh_pending {
                trace!(
                    "probe.deferred ykman={} crypto={} verification={}",
                    self.state.card_probe_state.yubikey.check.is_some(),
                    self.state.foreground_crypto_active(),
                    self.state.device_verification.running()
                );
            }
            self.state.card_probe_state.gpg.refresh_pending = true;
            return;
        }
        // Keep the initial loading state, then leave the last result on screen while the
        // background probe runs. An absent key should not flash "Checking" on every retry.
        if self.state.card_probe_state.gpg.last_checked.is_none()
            && self.state.card_status.connection != CardConnection::Connected
        {
            self.state.card_status.connection = CardConnection::Checking;
        }
        let executable = self.state.gpg.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        self.state.card_probe_state.gpg.refresh_pending = false;
        self.state.card_probe_state.gpg.detail_retry_at = None;
        self.state.card_probe_state.gpg.retry_at = None;
        let probe = CardProbe::new("gpg", self.state.card_refresh.generation(), receiver);
        let probe_id = probe.id();
        self.state.card_probe_state.gpg.check = Some(probe);
        std::thread::spawn(move || {
            let result = check_card_status(&executable, probe_id);
            trace!(
                "[card-detect] GnuPG probe completed: state={:?}, details={}",
                result.connection,
                result.details.is_some()
            );
            let _ = sender.send(result);
        });
    }

    pub(crate) fn start_yubikey_info_probe(&mut self) {
        if self.state.foreground_card_active()
            || self.state.yubikey_status.info.is_some()
            || self.state.card_probe_state.yubikey.check.is_some()
            || self.state.yubikey_usb_watcher.present != Some(true)
            || self.state.yubikey_status.usb_product_id().is_none()
        {
            return;
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let probe = CardProbe::new("ykman-hid", self.state.card_refresh.generation(), receiver);
        let probe_id = probe.id();
        self.state.card_probe_state.yubikey.check = Some(probe);
        std::thread::spawn(move || {
            let _ = sender.send(query_yubikey_info(probe_id));
        });
    }

    pub(super) fn poll_card_probes(&mut self, cx: &mut Context<Self>) {
        let probes = &mut self.state.card_probe_state;
        let refresh = &self.state.card_refresh;
        if let Some(ProbeResult::Current(info)) =
            CardProbe::take_result(&mut probes.yubikey.check, refresh)
            && self.state.yubikey_usb_watcher.present == Some(true)
            && self.state.yubikey_status.info.as_ref() != Some(&info)
        {
            self.state.yubikey_status.info = Some(info);
            cx.notify();
        }

        let gpg = &mut probes.gpg;
        let Some(result) = CardProbe::take_result(&mut gpg.check, refresh) else {
            return;
        };
        gpg.last_checked = Some(Instant::now());
        gpg.refresh_pending = false;
        match result {
            ProbeResult::Current(result) => {
                self.state.card_refresh.probe_completed();
                self.apply_card_probe(result, cx);
            }
            ProbeResult::Stale => {
                trace!("[card-detect] Discarding obsolete probe");
                self.start_card_check();
            }
            ProbeResult::Disconnected => {
                let delay = self.state.card_refresh.disconnected_retry_delay();
                gpg.retry_at = Some(Instant::now() + delay);
                cx.notify();
                trace!(
                    "[card-detect] Probe worker disconnected; retrying in {}ms",
                    delay.as_millis()
                );
            }
        }
    }

    pub(super) fn retry_card_probes(&mut self) {
        let probes = &self.state.card_probe_state;
        if probes.gpg.check.is_some() {
            return;
        }
        let pending = probes.gpg.refresh_pending && !probes.running();
        let gpg = &mut self.state.card_probe_state.gpg;
        let due = |at: &mut Instant| *at <= Instant::now();
        let retry_worker = gpg.retry_at.take_if(due).is_some();
        let retry_details = self.state.yubikey_usb_watcher.present == Some(true)
            && self.state.card_status.details.is_none()
            && gpg.detail_retry_at.take_if(due).is_some();
        if pending || retry_worker || retry_details {
            self.start_card_check();
        }
    }

    fn apply_card_probe(&mut self, result: CardProbeResult, cx: &mut Context<Self>) {
        trace!(
            "[card-detect] Applying current probe: state={:?}, details={}",
            result.connection,
            result.details.is_some()
        );
        // The optional HID query does not depend on OpenPGP enumeration.
        // Start it between GPG probes so it never competes with a running check.
        self.start_yubikey_info_probe();
        if self.state.yubikey_usb_watcher.present == Some(true)
            && (result.connection != CardConnection::Connected || result.details.is_none())
        {
            // A miss during enumeration does not invalidate physical presence or
            // details already obtained for this same insertion.
            self.state.card_status.connection = CardConnection::Connected;
            if self.state.card_status.details.is_none() {
                let delay = self.state.card_refresh.retry_delay();
                self.state.card_probe_state.gpg.detail_retry_at = Some(Instant::now() + delay);
                trace!(
                    "[card-detect] Card details not ready; retrying in {}ms",
                    delay.as_millis()
                );
            }
            cx.notify();
            return;
        }
        // Busy is inconclusive, so keep any already connected card on screen.
        if result.connection == CardConnection::Busy {
            if self.state.card_status.connection != CardConnection::Connected {
                self.state.card_status.connection = CardConnection::Busy;
                self.state.card_status.details = None;
                cx.notify();
            }
            return;
        }
        let changed = self.state.card_status.connection != result.connection
            || self.state.card_status.details != result.details;
        self.state.card_status.connection = result.connection;
        self.state.card_status.details = result.details;
        if self.state.card_status.connection != CardConnection::Connected {
            self.state.device_verification.invalidate();
            self.state.navigation.card_unavailable();
        } else if self.state.card_status.details.is_some() {
            self.state.card_probe_state.gpg.detail_retry_at = None;
            self.state.card_refresh.completed();
        }
        if changed {
            cx.notify();
        }
    }
}

#[cfg(test)]
#[gpui::test]
fn missing_details_recover_or_clear_on_removal(cx: &mut gpui::TestAppContext) {
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |window, cx| {
            cx.new(|cx| {
                PassApp::new(
                    Options {
                        store: None,
                        gpg: PathBuf::from("/nonexistent/gpg"),
                        demo: true,
                        loading_demo: false,
                        onboarding_demo: false,
                    },
                    window,
                    cx,
                )
            })
        })
        .unwrap()
    });
    window
        .update(cx, |app, _, cx| {
            app.state.card_refresh.observe(true);
            app.state.yubikey_usb_watcher.present = Some(true);
            let miss = || CardProbeResult {
                connection: CardConnection::NotDetected,
                details: None,
            };
            let mut complete = |app: &mut PassApp, result| {
                let (sender, receiver) = mpsc::channel();
                app.state.card_probe_state.gpg.check = Some(CardProbe::new(
                    "fixture",
                    app.state.card_refresh.generation(),
                    receiver,
                ));
                sender.send(result).unwrap();
                app.poll_card_probes(cx);
            };
            for attempt in 1..=5 {
                complete(app, miss());
                assert_eq!(app.state.card_refresh.details_delayed(), attempt >= 4);
                assert_eq!(app.state.card_status.connection, CardConnection::Connected);
                assert!(app.state.card_probe_state.gpg.detail_retry_at.is_some());
            }
            let ParsedCardStatus::Detected(details) =
                parse_card_status("Reader:Fixture:\nversion:0304:\n")
            else {
                panic!("expected card details");
            };
            complete(
                app,
                CardProbeResult {
                    connection: CardConnection::Connected,
                    details: Some(details),
                },
            );
            assert!(!app.state.card_refresh.details_delayed());
            assert!(app.state.card_probe_state.gpg.detail_retry_at.is_none());
            complete(app, miss());
            assert!(app.state.card_status.details.is_some());

            app.state.card_status.details = None;
            for _ in 0..4 {
                complete(app, miss());
            }
            assert!(app.state.card_refresh.details_delayed());
            app.apply_yubikey_usb_devices(HashSet::new(), cx);
            assert!(!app.state.card_refresh.details_delayed());
            assert!(app.state.card_probe_state.gpg.detail_retry_at.is_none());
            assert_eq!(
                app.state.card_status.connection,
                CardConnection::NotDetected
            );
        })
        .unwrap();
}
