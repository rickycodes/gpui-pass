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
        self.update_diagnostic_card();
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
        while let Some(watcher) = &self.state.yubikey_usb_watcher.watcher {
            match watcher.events.try_recv() {
                Err(mpsc::TryRecvError::Empty) => break,
                Ok(UsbCardEvent::Devices(devices)) => {
                    self.apply_yubikey_usb_devices(devices, cx);
                }
                Ok(UsbCardEvent::Failed) | Err(mpsc::TryRecvError::Disconnected) => {
                    trace!("watcher.failed kind=usb");
                    self.state.yubikey_usb_watcher.watcher = None;
                    self.state.yubikey_usb_watcher.retry_at =
                        Some(Instant::now() + WATCHER_RETRY_DELAY);
                }
            }
        }
    }

    fn poll_gpg_watcher(&mut self, cx: &mut Context<Self>) {
        while let Some(watcher) = &self.state.gpg_card_watcher.watcher {
            match watcher.events.try_recv() {
                Err(mpsc::TryRecvError::Empty) => break,
                Ok(CardWatchEvent::Ready) => {
                    if self.state.gpg_card_watcher.supported != Some(true) {
                        trace!("watcher.ready kind=gpg");
                    }
                    self.state.gpg_card_watcher.supported = Some(true);
                }
                Ok(CardWatchEvent::Status(present)) => {
                    trace!(
                        "card.presence source=gpg present={present:?} usb_present={:?}",
                        self.state.yubikey_usb_watcher.present
                    );
                    self.state.gpg_card_watcher.supported = Some(true);
                    self.apply_gpg_presence_hint(present, cx);
                }
                Ok(CardWatchEvent::Failed) | Err(mpsc::TryRecvError::Disconnected) => {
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
include!("../tests/card_presence.rs");
