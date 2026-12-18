use super::*;

impl PassApp {
    pub(crate) fn apply_card_presence_hint(&mut self, present: bool, cx: &mut Context<Self>) {
        let connection = if present {
            CardConnection::Connected
        } else {
            CardConnection::NotDetected
        };
        if self.state.yubikey_usb_watcher.present != Some(true) {
            self.state.card_refresh.observe(present);
        }
        if self.state.card_status.connection != connection {
            self.state.card_status.connection = connection;
            self.state.card_status.details = None;
            if !present {
                self.state.device_verification.invalidate();
                self.state.navigation.card_unavailable();
            }
            cx.notify();
        }
        if self.state.card_probe_state.running() || self.state.foreground_card_active() {
            self.state.card_probe_state.gpg.refresh_pending = true;
        } else {
            self.start_card_check();
        }
    }

    pub(crate) fn apply_yubikey_usb_devices(
        &mut self,
        devices: HashSet<String>,
        cx: &mut Context<Self>,
    ) {
        let identity_changed = self.state.card_refresh.observe_usb_devices(&devices);
        let present = !devices.is_empty();
        let previous = self.state.yubikey_usb_watcher.present;
        if previous == Some(present) && !identity_changed {
            return;
        }
        self.state.yubikey_usb_watcher.present = Some(present);
        trace!(
            "card.presence source=usb present={present} generation={}",
            self.state.card_refresh.generation()
        );
        if identity_changed && previous == Some(present) {
            self.clear_cached_card_identity(cx);
        }
        if present {
            self.state.card_probe_state.gpg.detail_retry_at = None;
            self.state.yubikey_status.usb_reader = usb_reader_for_yubikey(None);
        } else {
            self.state.device_verification.invalidate();
            self.state.yubikey_status.usb_reader = None;
            self.state.yubikey_status.info = None;
            // Keep tracking the old worker until it stops touching the device.
            self.state.card_probe_state.gpg.detail_retry_at = None;
        }
        self.apply_card_presence_hint(present, cx);
    }

    fn clear_cached_card_identity(&mut self, cx: &mut Context<Self>) {
        self.state.card_status.details = None;
        self.state.yubikey_status.info = None;
        self.state.device_verification.invalidate();
        self.state.card_probe_state.gpg.detail_retry_at = None;
        cx.notify();
    }

    pub(crate) fn poll_card_connection(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_os = "linux")]
        {
            // Watcher liveness does not guarantee event delivery. Reconcile
            // with physical presence even while udev is running, so a missed
            // event cannot leave an unplugged key marked as connected.
            if self
                .state
                .yubikey_usb_watcher
                .last_scan
                .is_none_or(|last| last.elapsed() >= USB_PRESENCE_SCAN_INTERVAL)
            {
                self.state.yubikey_usb_watcher.last_scan = Some(Instant::now());
                let devices = connected_yubikey_usb_paths();
                self.apply_yubikey_usb_devices(devices, cx);
            }
        }
        let usb_events = self
            .state
            .yubikey_usb_watcher
            .watcher
            .as_ref()
            .map(|watcher| watcher.events.try_iter().collect::<Vec<_>>())
            .unwrap_or_default();
        for event in usb_events {
            match event {
                UsbCardEvent::Devices(devices) => {
                    self.apply_yubikey_usb_devices(devices, cx);
                }
                UsbCardEvent::Failed => {
                    trace!("watcher.failed kind=usb");
                    self.state.yubikey_usb_watcher.watcher = None;
                    self.state.yubikey_usb_watcher.retry_at =
                        Some(Instant::now() + Duration::from_secs(2));
                }
            }
        }
        let paused = self.state.foreground_card_active();
        if paused != self.state.card_probe_state.polling_paused {
            self.state.card_probe_state.polling_paused = paused;
            trace!(
                "card.poll paused={} crypto={} verification={} details={}",
                paused,
                self.state.foreground_crypto_active(),
                self.state.device_verification.running(),
                self.state.card_status.details.is_some()
            );
        }
        if paused {
            return;
        }
        let watch_events = self
            .state
            .gpg_card_watcher
            .watcher
            .as_ref()
            .map(|watcher| watcher.events.try_iter().collect::<Vec<_>>())
            .unwrap_or_default();
        for event in watch_events {
            match event {
                CardWatchEvent::Ready => {
                    if self.state.gpg_card_watcher.supported != Some(true) {
                        trace!("watcher.ready kind=gpg");
                    }
                    self.state.gpg_card_watcher.supported = Some(true);
                }
                CardWatchEvent::Status(present) => {
                    trace!(
                        "card.presence source=gpg present={present:?} usb_present={:?}",
                        self.state.yubikey_usb_watcher.present
                    );
                    self.state.gpg_card_watcher.supported = Some(true);
                    if let Some(present) = present {
                        // A live USB event is authoritative for a YubiKey's physical
                        // presence; scdaemon can report a stale removal during reconnect.
                        if present || self.state.yubikey_usb_watcher.present != Some(true) {
                            if present && self.state.yubikey_usb_watcher.present == Some(true) {
                                self.state.card_refresh.identity_changed();
                                self.clear_cached_card_identity(cx);
                            }
                            self.apply_card_presence_hint(present, cx);
                        }
                    }
                    if present.is_none() {
                        if self.state.card_probe_state.gpg.check.is_some() {
                            self.state.card_probe_state.gpg.refresh_pending = true;
                        } else {
                            self.start_card_check();
                        }
                    }
                }
                CardWatchEvent::Failed => {
                    trace!("watcher.failed kind=gpg");
                    self.state.gpg_card_watcher.supported = Some(false);
                    self.state.gpg_card_watcher.watcher = None;
                    self.state.gpg_card_watcher.retry_at =
                        Some(Instant::now() + Duration::from_secs(2));
                }
            }
        }
        if let Some(completion) = self
            .state
            .card_probe_state
            .yubikey
            .check
            .as_ref()
            .and_then(|probe| probe.poll(&self.state.card_refresh))
        {
            self.state.card_probe_state.yubikey.check = None;
            if let ProbeResult::Current(info) = completion {
                if self.state.yubikey_usb_watcher.present == Some(true)
                    && self.state.yubikey_status.info.as_ref() != Some(&info)
                {
                    self.state.yubikey_status.info = Some(info);
                    cx.notify();
                }
            }
        }
        if let Some(completion) = self
            .state
            .card_probe_state
            .gpg
            .check
            .as_ref()
            .and_then(|probe| probe.poll(&self.state.card_refresh))
        {
            self.state.card_probe_state.gpg.check = None;
            self.state.card_probe_state.gpg.last_checked = Some(Instant::now());
            self.state.card_probe_state.gpg.refresh_pending = false;
            match completion {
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
                    self.state.card_probe_state.gpg.retry_at = Some(Instant::now() + delay);
                    trace!(
                        "[card-detect] Probe worker disconnected; retrying in {}ms",
                        delay.as_millis()
                    );
                }
            }
        }
        if self.state.gpg_card_watcher.watcher.is_none()
            && self
                .state
                .gpg_card_watcher
                .retry_at
                .is_some_and(|retry_at| retry_at <= Instant::now())
        {
            self.start_card_watcher();
        }
        if self.state.yubikey_usb_watcher.watcher.is_none()
            && self
                .state
                .yubikey_usb_watcher
                .retry_at
                .is_some_and(|retry_at| retry_at <= Instant::now())
        {
            self.start_usb_card_watcher(cx);
        }
        if !self.state.card_probe_state.running() && self.state.card_probe_state.gpg.refresh_pending
        {
            self.start_card_check();
        }
        if self.state.card_probe_state.gpg.check.is_none()
            && self
                .state
                .card_probe_state
                .gpg
                .retry_at
                .is_some_and(|retry_at| retry_at <= Instant::now())
        {
            self.state.card_probe_state.gpg.retry_at = None;
            self.start_card_check();
        }
        if self.state.yubikey_usb_watcher.present == Some(true)
            && self.state.card_status.details.is_none()
            && self.state.card_probe_state.gpg.check.is_none()
            && self
                .state
                .card_probe_state
                .gpg
                .detail_retry_at
                .is_some_and(|retry_at| retry_at <= Instant::now())
        {
            self.state.card_probe_state.gpg.detail_retry_at = None;
            self.start_card_check();
        }
        // Linux uses udev for YubiKey hotplug. Avoid repeated GnuPG status
        // probes when the persistent GnuPG watcher is disabled.
        #[cfg(not(target_os = "linux"))]
        if self.state.gpg_card_watcher.supported != Some(true)
            && !self.state.card_probe_state.running()
            && !(self.state.yubikey_usb_watcher.watcher.is_some()
                && self.state.yubikey_usb_watcher.present == Some(true))
            && self
                .state
                .card_probe_state
                .gpg
                .last_checked
                .is_none_or(|last| last.elapsed() >= Duration::from_secs(3))
        {
            self.start_card_check();
            cx.notify();
        }
    }
}

#[cfg(test)]
#[gpui::test]
fn move_defers_card_probes_but_not_usb_removal(cx: &mut gpui::TestAppContext) {
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: true,
        loading_demo: false,
        onboarding_demo: false,
    };
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |window, cx| {
            cx.new(|cx| PassApp::new(options, window, cx))
        })
        .unwrap()
    });
    window
        .update(cx, |app, _, cx| {
            let source = app.state.entries[0].clone();
            let mut dialog = MoveDialogState::new(source, vec!["other".into()]);
            let (sender, receiver) = mpsc::sync_channel(1);
            dialog.pending = Some(PendingMove {
                destination: Entry::from_relative_file("target.gpg").unwrap(),
                cancellation: Cancellation::default(),
                progress: OperationProgress::new(OperationStatus::working(
                    "status-preparing-entry-move",
                    "status-original-stays-until-destination-ready",
                )),
                receiver,
            });
            app.state.move_dialog = Some(dialog);
            app.state.custom_entry_name = "target".into();
            app.state.yubikey_usb_watcher.present = Some(true);
            app.state.card_status.connection = CardConnection::Connected;
            app.state.yubikey_status.usb_reader = Some(UsbReaderDetails {
                product: String::new(),
                vendor_id: 0x1050,
                product_id: 0,
                location: String::new(),
            });
            app.start_card_check();
            app.start_yubikey_info_probe();
            app.verify_device(cx);
            assert_eq!(
                app.state.device_verification.state(),
                VerificationState::Busy
            );
            assert!(!app.state.card_probe_state.running());
            assert!(app.state.card_probe_state.gpg.refresh_pending);

            app.cancel_move_entry(cx);
            assert!(
                app.state
                    .pending_move()
                    .unwrap()
                    .cancellation
                    .is_cancelled()
            );
            app.select_move_folder("other".into(), cx);
            app.replace_custom_entry_name(Some(0..6), "changed", cx);
            assert_eq!(app.state.custom_entry_name, "target");
            app.apply_yubikey_usb_devices(HashSet::new(), cx);
            assert_eq!(
                app.state.card_status.connection,
                CardConnection::NotDetected
            );
            assert!(app.state.yubikey_status.usb_reader.is_none());
            app.state.yubikey_usb_watcher.last_scan = Some(Instant::now());
            app.poll_card_connection(cx);
            assert!(!app.state.card_probe_state.running());

            sender.send(Err(Error::Cancelled)).unwrap();
            app.poll_move_entry(cx);
            assert!(app.state.move_dialog.is_none());
            assert!(app.state.custom_entry_name.is_empty());
            app.poll_card_connection(cx);
            assert!(app.state.card_probe_state.gpg.check.is_some());
            assert!(!app.state.card_probe_state.gpg.refresh_pending);
        })
        .unwrap();
}
