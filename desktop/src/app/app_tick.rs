use super::*;

impl PassApp {
    pub(super) fn run_tick(&mut self, cx: &mut Context<Self>) {
        self.tick(cx);
        self.schedule_tick(cx);
    }

    pub(super) fn schedule_tick(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let deadline = self.next_tick(now);
        // Never postpone an existing deadline, even under continuous input.
        if self.timer.as_ref().is_some_and(|(at, _)| *at <= deadline) {
            return;
        }
        let timer = cx
            .background_executor()
            .timer(deadline.saturating_duration_since(now));
        let task = cx.spawn(async move |entity, cx| {
            timer.await;
            let _ = entity.update(cx, |app, cx| {
                app.timer = None;
                app.run_tick(cx);
            });
        });
        self.timer = Some((deadline, task));
    }

    fn next_tick(&self, now: Instant) -> Instant {
        let state = &self.state;
        let active = now + constants::ACTIVE_POLL_INTERVAL;
        let idle = now + constants::IDLE_POLL_INTERVAL;
        if state.lock.locked() {
            return if state.lock.checking() || (state.active && state.clipboard.active()) {
                active
            } else {
                idle
            };
        }

        let polling = state.foreground_card_active()
            || state.card_probe_state.running()
            || state.card_probe_state.gpg.refresh_pending
            || state.gpg_card_watcher.watcher.is_some()
            || state
                .onboarding
                .as_ref()
                .is_some_and(|setup| setup.pending.is_some())
            || state.session.revealed(now).is_some()
            || state.seconds != 0
            || (state.active && state.clipboard.active())
            || state.qr.is_open();
        let mut next = if polling { active } else { idle };
        if self.can_lock()
            && let Some(timeout) = state.lock.idle_timeout
        {
            next = next.min(state.lock.last_input.checked_add(timeout).unwrap_or(idle));
        }
        for deadline in [
            state.notification.as_ref().map(|notice| notice.expires_at),
            state.verification_notification_until,
            state.card_probe_state.gpg.retry_at,
            state.card_probe_state.gpg.detail_retry_at,
            state.yubikey_usb_watcher.retry_at,
            state.gpg_card_watcher.retry_at,
        ]
        .into_iter()
        .flatten()
        {
            // A due retry can be deferred while a foreground operation owns the card.
            next = next.min(if deadline <= now { active } else { deadline });
        }
        #[cfg(target_os = "linux")]
        if !self.skips_external_services() {
            next = next.min(state.yubikey_usb_watcher.next_scan(now));
        }
        if let Some(deadline) = self.next_store_check(now) {
            next = next.min(deadline);
        }
        next
    }

    pub(crate) fn tick(&mut self, cx: &mut Context<Self>) {
        diagnostics::performance_tick(self.store_is_loading(), self.state.active);
        if self.poll_lock(cx) {
            return;
        }
        self.poll_onboarding(cx);
        if self
            .state
            .device_verification
            .poll(self.state.card_refresh.generation())
        {
            cx.notify();
        }
        let verification_state = self.state.device_verification.state();
        if verification_state != self.state.verification_state_seen {
            self.state.verification_state_seen = verification_state;
            self.state.verification_notification_until = if matches!(
                verification_state,
                VerificationState::Idle | VerificationState::Pending
            ) {
                None
            } else {
                Some(Instant::now() + constants::NOTIFICATION_TIMEOUT)
            };
            cx.notify();
        }
        if self
            .state
            .verification_notification_until
            .is_some_and(|until| Instant::now() >= until)
        {
            self.state.verification_notification_until = None;
            cx.notify();
        }
        if !self.skips_external_services() {
            self.capture_card_status(cx);
            self.poll_card_connection(cx);
        }
        self.poll_store_changes(cx);
        self.poll_reveal(cx);
        self.poll_copy(cx);
        let now = Instant::now();
        if self
            .state
            .notification
            .as_ref()
            .is_some_and(|notification| now >= notification.expires_at)
        {
            self.state.notification = None;
            cx.notify();
        }
        let clipboard_now = cx.background_executor().now();
        let clipboard_seconds = self.state.clipboard.remaining_seconds(clipboard_now);
        // Wayland ignores clipboard writes from unfocused windows; retain the lease until focus returns.
        if self.state.active && self.state.clipboard_seconds != clipboard_seconds {
            if let Some(item) = self
                .state
                .clipboard
                .poll(cx.read_from_clipboard(), clipboard_now)
            {
                cx.write_to_clipboard(item);
            }
            self.state.clipboard_seconds = self.state.clipboard.remaining_seconds(clipboard_now);
            cx.notify();
        }
        if self.state.qr.tick(now) {
            cx.notify();
        }
        if self.state.session.expire(now) {
            self.clear_edit();
            if matches!(self.state.qr, QrState::PreparingEntry | QrState::Entry(..)) {
                self.clear_qr();
            }
            cx.notify();
        }
        let seconds = self.state.session.remaining_seconds(Instant::now());
        if self.state.seconds != seconds {
            self.state.seconds = seconds;
            cx.notify();
        }
        self.poll_save(cx);
        self.poll_move_entry(cx);
        let status = self.state.operation_status();
        if self.state.last_operation_status != status {
            self.state.last_operation_status = status;
            cx.notify();
        }
    }

    fn poll_save(&mut self, cx: &mut Context<Self>) {
        let Some(save) = &self.state.saving else {
            return;
        };
        let result = match save.worker.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        let save = self.state.saving.take().expect("save was pending");
        let cancelled = save.worker.cancellation.is_cancelled();
        if cancelled {
            if save.kind == SaveKind::Edit {
                self.cancel_edit(cx);
            } else {
                self.close_composer(cx);
            }
        }
        match result.transpose() {
            Ok(Some(SavedEntry::Edited {
                entry,
                revision,
                secret,
            })) => {
                let now = Instant::now();
                if self.state.active
                    && self.state.entry_edit.editing
                    && self.state.session.accept_saved_edit(&entry, secret, now)
                {
                    let edit = &mut self.state.entry_edit;
                    edit.dirty = false;
                    edit.conflict = false;
                    edit.revision = Some(revision);
                    self.state.revealed_revision = Some(revision);
                    self.state.seconds = self.state.session.remaining_seconds(now);
                } else {
                    self.clear_edit();
                }
                self.set_success(i18n::text("entry-updated"));
            }
            Ok(Some(SavedEntry::Composed { entry, generated })) => {
                let index = self.state.insert_entry(entry);
                self.state.query.clear();
                self.state.selection = 0..0;
                self.state.marked = None;
                self.filter(cx);
                self.state
                    .session
                    .select(Some(self.state.entries[index].clone()));
                if cancelled {
                    self.set_message(i18n::text("entry-saved-before-cancellation"));
                } else {
                    if let Some(secret) = generated {
                        let name = self.state.entries[index].name().to_owned();
                        self.copy_to_clipboard(secret.expose().to_owned(), name, cx);
                    }
                    self.clear_create_entry();
                    self.set_success(i18n::text("custom-entry-saved"));
                }
            }
            Err(Error::Cancelled) if cancelled => self.set_message(i18n::text("error-cancelled")),
            Err(error) => {
                let conflict = matches!(error, Error::EntryConflict);
                let message =
                    if conflict && save.kind == SaveKind::Edit && self.state.entry_edit.editing {
                        self.state.entry_edit.conflict = true;
                        self.state.session.invalidate_original();
                        i18n::text("edit-conflict-notice")
                    } else if conflict && save.kind != SaveKind::Edit {
                        i18n::text("overwrite-entry-conflict")
                    } else {
                        i18n::core_error(&error)
                    };
                self.set_error(message);
            }
            Ok(None) => {
                self.set_error(i18n::text("entry-save-interrupted"));
            }
        }
        cx.notify();
    }

    pub(crate) fn persist_store_path(&mut self, path: &std::path::Path, failure_id: &str) {
        if let Err(error) = store_config::save_store_path(path) {
            let mut args = FluentArgs::new();
            args.set("error", error.to_string());
            self.set_error(i18n::text_with_args(failure_id, &args));
        }
    }

    pub(crate) fn show_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.set_error(message);
        cx.notify();
    }

    pub(crate) fn update_diagnostic_card(&self) {
        self.state.operation_log.update(
            self.state.card_status.connection,
            self.state.yubikey_usb_watcher.present,
            self.state.card_status.details.is_some(),
        );
    }

    pub(crate) fn start_operation(&self, kind: &'static str) -> operation_log::Operation {
        self.update_diagnostic_card();
        self.state.operation_log.start(kind)
    }

    pub(crate) fn operation_gpg(
        &mut self,
        kind: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<(Gpg, operation_log::Operation)> {
        let operation = self.start_operation(kind);
        match Gpg::new(&self.state.gpg) {
            Ok(gpg) => Some((
                gpg.with_card_preflight(self.state.needs_card_preflight()),
                operation,
            )),
            Err(error) => {
                self.show_error(i18n::core_error(&error), cx);
                let _ = operation.finish::<()>(Err(error), None);
                None
            }
        }
    }

    pub(crate) fn set_message(&mut self, message: String) {
        self.set_notification(message, NotificationKind::Info);
    }

    pub(crate) fn set_success(&mut self, message: String) {
        self.set_notification(message, NotificationKind::Success);
    }

    pub(crate) fn set_error(&mut self, message: String) {
        self.set_notification(message, NotificationKind::Error);
    }

    fn set_notification(&mut self, message: String, kind: NotificationKind) {
        self.state.notification = Some(TransientNotification {
            message: message.into(),
            kind,
            expires_at: Instant::now() + constants::NOTIFICATION_TIMEOUT,
        });
    }

    pub(crate) fn clear_message(&mut self) {
        self.state.notification = None;
    }
}
