use super::*;

impl PassApp {
    pub(crate) fn tick(&mut self, cx: &mut Context<Self>) {
        diagnostics::performance_tick(self.store_is_loading(), self.state.active);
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
        if let Some(result) = self
            .state
            .load
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok())
        {
            self.state.load = None;
            let preview = self.state.preview_store_load;
            self.state.preview_store_load = false;
            match result {
                Ok((store, entries)) => {
                    let initialized = store.has_root_recipient_policy().unwrap_or(true);
                    self.start_store_change_watcher(store.root().to_path_buf());
                    self.state.store = Some(store);
                    self.state.entries = entries;
                    if !initialized && self.state.entries.is_empty() {
                        if let Some(path) = self.state.path.clone() {
                            self.open_onboarding(path, preview, cx);
                        }
                    } else {
                        self.filter(cx);
                    }
                    if let Some(path) = self.state.persist_path_on_open.take() {
                        if let Err(error) = store_config::save_store_path(&path) {
                            let mut args = FluentArgs::new();
                            args.set("error", error.to_string());
                            self.set_error(i18n::text_with_args(
                                "opened-store-location-save-failed",
                                &args,
                            ));
                        }
                    }
                }
                Err(error) => {
                    if preview {
                        if let Some(path) = self.state.path.clone() {
                            self.open_onboarding(path, true, cx);
                            self.set_error(i18n::core_error(&error));
                        }
                    } else if self.state.path.as_ref().is_some_and(|path| !path.exists()) {
                        if let Some(path) = self.state.path.clone() {
                            self.open_onboarding(path, false, cx);
                        }
                        self.state.persist_path_on_open = None;
                    } else {
                        self.state.persist_path_on_open = None;
                        self.set_error(i18n::core_error(&error));
                    }
                }
            }
            cx.notify();
        }
        self.poll_store_changes(cx);
        // Leave QR decrypt results queued while GPG pinentry owns focus.
        let defer_qr_reveal = !self.state.active
            && self.state.qr_source == Some(QrSource::Entry)
            && self.state.qr_image.is_none();
        if !defer_qr_reveal {
            if let Some(result) = self
                .state
                .reveal
                .as_ref()
                .and_then(|(_, receiver)| receiver.try_recv().ok())
            {
                let (request, _) = self.state.reveal.take().expect("request available");
                match result {
                    Ok((secret, revision)) => {
                        if self.state.qr_source == Some(QrSource::Entry)
                            && self.state.session.selected() == Some(&request.entry)
                        {
                            self.state.qr_image = Some(QrCodeImage::for_entry(secret.expose()));
                            self.state.qr_revision = revision;
                            self.state.session.hide();
                            self.state.revealed_revision = None;
                            self.start_qr_timeout();
                        } else if !self.state.session.finish_reveal(
                            &request,
                            secret,
                            self.state.active,
                            Instant::now(),
                        ) {
                            self.set_error(i18n::text("entry-stayed-hidden"));
                            self.clear_qr();
                        } else {
                            self.state.revealed_revision = revision;
                        }
                    }
                    Err(error) => {
                        if self.state.session.fail_reveal(&request) {
                            self.clear_qr();
                            self.set_error(i18n::core_error(&error));
                        }
                    }
                }
                cx.notify();
            }
        }
        if let Some(result) = self
            .state
            .copy_pending
            .as_ref()
            .and_then(|pending| pending.receiver.try_recv().ok())
        {
            let pending = self
                .state
                .copy_pending
                .take()
                .expect("copy request available");
            let entry = pending.entry.clone();
            if self.state.active && self.state.session.selected() == Some(&entry) {
                match result {
                    Ok(secret) => {
                        self.copy_to_clipboard(
                            secret.expose().to_owned(),
                            entry.name().to_owned(),
                            cx,
                        );
                    }
                    Err(error) => self.set_error(i18n::core_error(&error)),
                }
            }
            cx.notify();
        }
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
        if self
            .state
            .qr_deadline
            .is_some_and(|deadline| now >= deadline)
        {
            self.clear_qr();
            cx.notify();
        }
        let qr_remaining_seconds = self.state.qr_deadline.map(|deadline| {
            let remaining = deadline.saturating_duration_since(now);
            remaining
                .as_secs()
                .saturating_add(u64::from(remaining.subsec_nanos() > 0))
        });
        if self.state.qr_remaining_seconds != qr_remaining_seconds {
            self.state.qr_remaining_seconds = qr_remaining_seconds;
            cx.notify();
        }
        if self.state.session.expire(now) {
            if self.state.qr_source == Some(QrSource::Entry) {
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
        let result = match save.receiver.try_recv() {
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
