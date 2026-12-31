use super::*;

impl PassApp {
    pub(super) fn clear_edit(&mut self) {
        if self.state.entry_edit.editing {
            self.state.entry_edit = Default::default();
            self.state.composer_content.zeroize();
            self.state.composer_input.reset();
        }
        if !self.state.navigation.composer_open() {
            self.state.composer_editor_layout = None;
        }
    }

    pub(super) fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        self.state.session.hide();
        self.state.revealed_revision = None;
        self.clear_edit();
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
        if self.defer_edit_exit(EditExit::Create, cx) {
            return;
        }
        self.cancel_edit(cx);
        self.state.device_verification.cancel();
        self.state.copy_pending = None;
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
            && !self.state.entry_edit.dirty
            && !self.state.session.is_pending()
            && self.state.copy_pending.is_none()
    }

    pub(super) fn request_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_modify_entry() {
            return;
        }
        if let Some(entry) = self.state.session.selected().cloned() {
            self.clear_qr();
            self.clear_edit();
            self.state.session.hide();
            self.state.reveal = None;
            self.state.pending_confirmation = Some(PendingConfirmation::Delete(entry));
            self.state.keyboard.remember(window, cx);
            self.state.focus.focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn begin_edit(&mut self, cx: &mut Context<Self>) {
        if self.state.entry_edit.editing || self.state.saving.is_some() {
            return;
        }
        let Some(secret) = self.state.session.revealed(Instant::now()) else {
            return;
        };
        if !editor_input::supported(secret.expose()) {
            return;
        }
        self.state.composer_content = Zeroizing::new(secret.expose().to_owned());
        self.state.entry_edit.revision = self.state.revealed_revision;
        self.state.entry_edit.editing = true;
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
        if !self.state.entry_edit.dirty
            || self.state.entry_edit.pending_exit.is_some()
            || self
                .state
                .session
                .reveal_deadline(&Instant::now())
                .is_none()
            || self.state.saving.is_some()
            || self.state.move_dialog.is_some()
        {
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
        let Some((gpg, operation)) = self.operation_gpg("edit", cx) else {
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
            operation,
            move |cancel, progress| {
                let revision = gpg.update_entry_if_unchanged(
                    &store, &entry, &secret, &revision, cancel, progress,
                )?;
                Ok(SavedEntry::Edited {
                    entry,
                    revision,
                    secret,
                })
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
