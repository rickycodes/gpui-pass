use super::*;

impl PassApp {
    pub(super) fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        if !self.state.entry_edit.editing || self.state.saving.is_some() {
            return;
        }
        let had_conflict = self.state.entry_edit.conflict;
        self.state.entry_edit = Default::default();
        if had_conflict {
            self.state.session.hide();
            self.state.revealed_revision = None;
        }
        self.state.composer_content.zeroize();
        self.state.composer_input.set_cursor(0);
        self.state.composer_input.marked = None;
        self.state.composer_editor_layout = None;
        cx.notify();
    }

    pub(super) fn open_create_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.navigation.composer_open() || self.state.pending_confirmation.is_some() {
            return;
        }
        if self.state.saving.is_some() {
            return;
        }
        if self.state.demo || self.state.store.is_none() || self.state.onboarding.is_some() {
            return self.show_error(i18n::text("custom-entry-store-required"), cx);
        }
        self.cancel_edit(cx);
        self.state.device_verification.cancel();
        self.state.copy_pending = None;
        self.state.session.hide();
        self.state.reveal = None;
        self.clear_create_entry();
        self.state.keyboard.remember(window, cx);
        self.state.custom_entry_name_focus.focus(window, cx);
        self.state.navigation.open_composer();
        self.clear_message();
        cx.notify();
    }

    pub(super) fn can_modify_entry(&self) -> bool {
        self.state.saving.is_none()
            && self.state.pending_confirmation.is_none()
            && self.state.move_dialog.is_none()
            && !self.state.entry_edit.editing
            && !self.state.session.is_pending()
            && self.state.copy_pending.is_none()
    }

    pub(super) fn request_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_modify_entry() {
            return;
        }
        if let Some(entry) = self.state.session.selected().cloned() {
            self.clear_qr();
            self.state.session.hide();
            self.state.reveal = None;
            self.state.pending_confirmation = Some(PendingConfirmation::Delete(entry));
            self.state.keyboard.remember(window, cx);
            self.state.focus.focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn begin_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
            return;
        }
        self.clear_qr();
        let Some(secret) = self.state.session.revealed(Instant::now()) else {
            return self.show_error(i18n::text("edit-entry-reveal-required"), cx);
        };
        if !editor_input::supported(secret.expose()) {
            return self.show_error(i18n::text("editor-limit"), cx);
        }
        self.state.composer_content = Zeroizing::new(secret.expose().to_owned());
        let len = self.state.composer_content.len();
        self.state.composer_input.move_to_end(len);
        self.state.entry_edit.revision = self.state.revealed_revision;
        self.state.entry_edit.editing = true;
        self.state.entry_edit.conflict = false;
        self.state.composer_editor_layout = None;
        self.state.composer_content_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn overwrite_conflicted_edit(&mut self, cx: &mut Context<Self>) {
        if !self.state.entry_edit.conflict || self.state.saving.is_some() {
            return;
        }
        let Some(entry) = self.state.session.selected() else {
            return;
        };
        let Some(store) = self.state.store.as_ref() else {
            return;
        };
        match store.entry_revision(entry) {
            Ok(revision) => {
                self.state.entry_edit.revision = Some(revision);
                self.save_edit(cx);
            }
            Err(error) => self.show_error(i18n::core_error(&error), cx),
        }
    }

    pub(super) fn discard_conflicted_edit(&mut self, cx: &mut Context<Self>) {
        if !self.state.entry_edit.conflict || self.state.saving.is_some() {
            return;
        }
        self.cancel_edit(cx);
        self.set_message(i18n::text("edit-conflict-discarded"));
        cx.notify();
    }

    pub(super) fn save_edit(&mut self, cx: &mut Context<Self>) {
        if self.state.saving.is_some() || self.state.move_dialog.is_some() {
            return;
        }
        let Some(entry) = self.state.session.selected().cloned() else {
            return;
        };
        let Some(store) = self.state.store.clone() else {
            return self.show_error(i18n::text("edit-entry-store-required"), cx);
        };
        let Some(revision) = self.state.entry_edit.revision else {
            return self.show_error(i18n::text("edit-entry-reopen-required"), cx);
        };
        let secret = match self.state.composer_secret() {
            Ok(secret) => secret,
            Err(error) => return self.show_error(i18n::core_error(&error), cx),
        };
        let Some(gpg) = self.operation_gpg(cx) else {
            return;
        };
        let status = OperationStatus::working(
            "status-preparing-entry-update",
            "status-updated-content-stays-in-memory-until-encryption",
        );
        self.invalidate_store_change_scan();
        self.state.saving = Some(PendingSave::start(
            SaveKind::Edit,
            status,
            move |cancel, progress| {
                gpg.update_entry_if_unchanged(
                    &store, &entry, &secret, &revision, cancel, progress,
                )?;
                Ok((entry, None))
            },
        ));
        self.clear_message();
        cx.notify();
    }

    pub(super) fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        let Some(PendingConfirmation::Delete(entry)) = self.state.pending_confirmation.take()
        else {
            return;
        };
        self.invalidate_store_change_scan();
        let result = self
            .state
            .store
            .as_ref()
            .ok_or(Error::InvalidEntry)
            .and_then(|store| store.remove_entry(&entry));
        // A failed directory sync happens after unlink, so the entry is already gone.
        if matches!(result, Ok(()) | Err(Error::DeletionNotSynced)) {
            self.clear_qr();
            self.state.session.hide();
            self.state.reveal = None;
            self.state.revealed_revision = None;
            self.state.entries.retain(|existing| existing != &entry);
            self.filter(cx);
        }
        if let Err(error) = result {
            self.set_error(i18n::core_error(&error));
        }
        cx.notify();
    }
}
