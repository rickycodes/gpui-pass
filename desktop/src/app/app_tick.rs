use super::*;

impl PassApp {
    pub(crate) fn tick(&mut self, cx: &mut Context<Self>) {
        diagnostics::performance_tick(self.store_is_loading(), self.state.active);
        if self.poll_lock(cx) {
            return;
        }
        self.poll_onboarding(cx);
        self.poll_onboarding_recipient(cx);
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
        let clipboard_seconds = self.state.clipboard.remaining_seconds(now);
        // Wayland ignores clipboard writes from unfocused windows; retain the lease until focus returns.
        if self.state.active && self.state.clipboard_seconds != clipboard_seconds {
            if let Some(item) = self.state.clipboard.poll(cx.read_from_clipboard(), now) {
                cx.write_to_clipboard(item);
            }
            self.state.clipboard_seconds = self.state.clipboard.remaining_seconds(now);
            cx.notify();
        }
        if self.state.qr.tick(now) {
            cx.notify();
        }
        if self.state.session.expire(now) {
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
        match result.transpose() {
            Ok(Some((entry, _))) if save.kind == SaveKind::Edit => {
                self.cancel_edit(cx);
                self.state.session.select(Some(entry));
                self.set_message(i18n::text("entry-updated"));
            }
            Ok(Some((entry, generated))) => {
                let name = entry.name().to_owned();
                if let Some(index) = self
                    .state
                    .entries
                    .iter()
                    .position(|existing| existing.name() == name)
                {
                    self.state.entries[index] = entry;
                } else {
                    self.state.entries.push(entry);
                }
                self.state.entries.sort_by_cached_key(|entry| {
                    (entry.name().to_lowercase(), entry.name().to_owned())
                });
                self.state.query.clear();
                self.state.selection = 0..0;
                self.state.marked = None;
                self.filter(cx);
                self.state.session.select(
                    self.state
                        .entries
                        .iter()
                        .find(|entry| entry.name() == name)
                        .cloned(),
                );
                if let Some(secret) = generated {
                    self.copy_to_clipboard(secret.expose().to_owned(), name, cx);
                }
                self.clear_create_entry();
                self.set_message(i18n::text("custom-entry-saved"));
            }
            Err(error) => {
                let conflict = matches!(error, Error::EntryConflict);
                self.state.entry_edit.conflict =
                    conflict && save.kind == SaveKind::Edit && self.state.entry_edit.editing;
                let message = if self.state.entry_edit.conflict {
                    i18n::text("edit-conflict-notice")
                } else if conflict && save.kind != SaveKind::Edit {
                    i18n::text("overwrite-entry-conflict")
                } else {
                    i18n::core_error(&error)
                };
                self.set_error(message);
            }
            Ok(None) => {
                self.state.entry_edit.conflict = false;
                self.set_error(i18n::text("entry-save-interrupted"));
            }
        }
        if save.close_composer {
            self.close_composer(cx);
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

    pub(crate) fn operation_gpg(&mut self, cx: &mut Context<Self>) -> Option<Gpg> {
        match Gpg::new(&self.state.gpg) {
            Ok(gpg) => Some(gpg),
            Err(error) => {
                self.show_error(i18n::core_error(&error), cx);
                None
            }
        }
    }

    pub(crate) fn set_message(&mut self, message: String) {
        self.set_notification(message, NotificationKind::Info);
    }

    pub(crate) fn set_error(&mut self, message: String) {
        self.set_notification(message, NotificationKind::Error);
    }

    fn set_notification(&mut self, message: String, kind: NotificationKind) {
        self.state.notification = Some(TransientNotification {
            message,
            kind,
            expires_at: Instant::now() + constants::NOTIFICATION_TIMEOUT,
        });
    }

    pub(crate) fn clear_message(&mut self) {
        self.state.notification = None;
    }
}
