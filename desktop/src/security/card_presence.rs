use super::watchers::WATCHER_RETRY_DELAY;
use super::*;

#[cfg(target_os = "linux")]
impl YubiKeyUsbWatcherState {
    pub(crate) fn next_scan(&self, now: Instant) -> Instant {
        // Keep the short missed-removal bound. With no key and a live udev
        // monitor, insertion events wake us directly; sysfs is a backstop.
        let interval = if self.watcher.is_some() && self.present == Some(false) {
            constants::IDLE_POLL_INTERVAL
        } else {
            USB_PRESENCE_SCAN_INTERVAL
        };
        self.last_scan.map_or(now, |last| last + interval)
    }
}

impl PassApp {
    fn apply_card_presence_hint(&mut self, present: bool, cx: &mut Context<Self>) {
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
        // Keep tracking the old worker until it stops touching the device.
        self.state.card_probe_state.gpg.detail_retry_at = None;
        if present {
            self.state.yubikey_status.usb_reader = usb_reader_for_yubikey(None);
        } else {
            self.state.device_verification.invalidate();
            self.state.yubikey_status.usb_reader = None;
            self.state.yubikey_status.info = None;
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
        // Removal must invalidate the card even during a foreground operation.
        self.poll_usb_presence(cx);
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
        self.poll_gpg_watcher(cx);
        self.poll_card_probes(cx);
        self.retry_card_watchers(cx);
        self.retry_card_probes();
        #[cfg(not(target_os = "linux"))]
        self.poll_unwatched_card(cx);
    }

    fn poll_usb_presence(&mut self, cx: &mut Context<Self>) {
        // Reconcile missed events even while udev is running.
        #[cfg(target_os = "linux")]
        {
            let now = cx.background_executor().now();
            if self.state.yubikey_usb_watcher.next_scan(now) <= now {
                self.state.yubikey_usb_watcher.last_scan = Some(now);
                self.apply_yubikey_usb_devices(connected_yubikey_usb_paths(), cx);
            }
        }
        while let Some(event) = self
            .state
            .yubikey_usb_watcher
            .watcher
            .as_ref()
            .and_then(|watcher| watcher.events.try_recv().ok())
        {
            match event {
                UsbCardEvent::Devices(devices) => {
                    self.apply_yubikey_usb_devices(devices, cx);
                }
                UsbCardEvent::Failed => {
                    trace!("watcher.failed kind=usb");
                    self.state.yubikey_usb_watcher.watcher = None;
                    self.state.yubikey_usb_watcher.retry_at =
                        Some(Instant::now() + WATCHER_RETRY_DELAY);
                }
            }
        }
    }

    fn poll_gpg_watcher(&mut self, cx: &mut Context<Self>) {
        while let Some(event) = self
            .state
            .gpg_card_watcher
            .watcher
            .as_ref()
            .and_then(|watcher| watcher.events.try_recv().ok())
        {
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
                    self.apply_gpg_presence_hint(present, cx);
                }
                CardWatchEvent::Failed => {
                    trace!("watcher.failed kind=gpg");
                    self.state.gpg_card_watcher.supported = Some(false);
                    self.state.gpg_card_watcher.watcher = None;
                    self.state.gpg_card_watcher.retry_at =
                        Some(Instant::now() + WATCHER_RETRY_DELAY);
                }
            }
        }
    }

    fn apply_gpg_presence_hint(&mut self, present: Option<bool>, cx: &mut Context<Self>) {
        let Some(present) = present else {
            if self.state.card_probe_state.gpg.check.is_some() {
                self.state.card_probe_state.gpg.refresh_pending = true;
            } else {
                self.start_card_check();
            }
            return;
        };
        if self.state.yubikey_usb_watcher.present == Some(true) {
            // scdaemon can report a stale removal during USB reconnect.
            if !present {
                return;
            }
            self.state.card_refresh.identity_changed();
            self.clear_cached_card_identity(cx);
        }
        self.apply_card_presence_hint(present, cx);
    }

    fn retry_card_watchers(&mut self, cx: &mut Context<Self>) {
        let gpg = &self.state.gpg_card_watcher;
        if gpg.watcher.is_none() && gpg.retry_at.is_some_and(|at| at <= Instant::now()) {
            self.start_card_watcher();
        }
        let usb = &self.state.yubikey_usb_watcher;
        if usb.watcher.is_none() && usb.retry_at.is_some_and(|at| at <= Instant::now()) {
            self.start_usb_card_watcher(cx);
        }
    }

    // Linux relies on udev instead of periodically probing GnuPG.
    #[cfg(not(target_os = "linux"))]
    fn poll_unwatched_card(&mut self, cx: &mut Context<Self>) {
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
    let window = cx.add_window(|window, cx| PassApp::new(options, window, cx));
    window
        .update(cx, |app, _, cx| {
            let source = app.state.entries[0].clone();
            let mut dialog =
                MoveDialogState::new(EntryTransfer::Move, source, vec!["other".into()]);
            let (sender, receiver) = mpsc::sync_channel(1);
            dialog.pending = Some(PendingMove {
                destination: Entry::from_relative_file("target.gpg").unwrap(),
                worker: Worker {
                    cancellation: Cancellation::default(),
                    progress: OperationProgress::new(OperationStatus::working(
                        "status-preparing-entry-move",
                        "status-original-stays-until-destination-ready",
                    )),
                    receiver,
                },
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
                    .worker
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
