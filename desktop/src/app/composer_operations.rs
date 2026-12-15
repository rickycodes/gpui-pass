use super::*;

impl PassApp {
    pub(super) fn reset_composer_cursor(&mut self) {
        let len = self.state.composer_content.len();
        self.state.composer_input.move_to_end(len);
        self.state.composer_editor_layout = None;
    }

    pub(super) fn clear_create_entry(&mut self) {
        self.clear_qr();
        self.state.custom_entry_name.zeroize();
        self.state.custom_entry_name_input.reset();
        self.state.composer_content.zeroize();
        self.state.composer_mode = ComposerMode::New;
        self.reset_composer_cursor();
    }

    pub(super) fn open_create_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.navigation.composer_open() || self.state.pending_confirmation.is_some() {
            return;
        }
        if self.state.saving.is_some() {
            return;
        }
        if self.state.demo || self.state.store.is_none() || self.state.onboarding.is_some() {
            self.set_error(i18n::text("custom-entry-store-required"));
            cx.notify();
            return;
        }
        self.cancel_edit(cx);
        self.state.device_verification.cancel();
        self.state.copy_pending = None;
        self.state.session.hide();
        self.state.reveal = None;
        self.clear_create_entry();
        self.state.custom_entry_name_focus.focus(window);
        self.state.navigation.open_composer();
        self.clear_message();
        cx.notify();
    }

    pub(super) fn composer_options(&self) -> GeneratorOptions {
        GeneratorOptions {
            words: self.state.generation_words,
            add_digits: self.state.generation_digits,
            add_separators: self.state.generation_separators,
        }
    }
    pub(super) fn select_composer_mode(&mut self, mode: ComposerMode, cx: &mut Context<Self>) {
        self.clear_qr();
        self.state.composer_mode = mode;
        cx.notify();
    }

    pub(super) fn set_composer_strength_from_x(&mut self, x: gpui::Pixels, cx: &mut Context<Self>) {
        let Some(bounds) = self.state.composer_slider_bounds else {
            return;
        };
        let fraction = ((x - bounds.origin.x) / bounds.size.width).clamp(0., 1.);
        let words = MIN_MEMORABLE_WORDS
            + (fraction * (MAX_MEMORABLE_WORDS - MIN_MEMORABLE_WORDS) as f32).round() as usize;
        if words != self.state.generation_words {
            self.state.generation_words = words;
            cx.notify();
        }
    }

    pub(super) fn generate_into_contents(&mut self, cx: &mut Context<Self>) {
        self.clear_qr();
        let result = match self.state.composer_mode {
            ComposerMode::New => return,
            ComposerMode::Memorable => generate_memorable_password(self.composer_options()),
            ComposerMode::PassDefault => return,
        };
        match result {
            Ok(secret) => {
                self.state.composer_content = Zeroizing::new(secret.expose().to_owned());
                self.reset_composer_cursor();
                cx.notify();
            }
            Err(error) => {
                self.set_error(i18n::core_error(&error));
                cx.notify();
            }
        }
    }

    pub(super) fn close_composer(&mut self, cx: &mut Context<Self>) {
        self.clear_qr();
        if let Some(save) = &mut self.state.saving {
            if save.kind != SaveKind::Edit {
                save.cancellation.cancel();
                save.close_composer = true;
                self.set_message(i18n::text("canceling-entry-creation"));
                cx.notify();
            }
            return;
        }
        self.state.navigation.close_composer();
        self.clear_create_entry();
        cx.notify();
    }

    pub(super) fn save_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.saving.is_some() || self.state.pending_confirmation.is_some() {
            return;
        }
        if self.state.demo {
            self.set_error(i18n::text("custom-entry-store-required"));
            cx.notify();
            return;
        }
        let name = self.state.custom_entry_name.trim();
        let name = name.strip_suffix(ENTRY_SUFFIX).unwrap_or(name);
        if name.is_empty() {
            self.set_error(i18n::text("custom-entry-name-required"));
            cx.notify();
            return;
        }
        let entry = match Entry::from_relative_file(format!("{name}{ENTRY_SUFFIX}")) {
            Ok(entry) => entry,
            Err(error) => {
                self.set_error(i18n::core_error(&error));
                cx.notify();
                return;
            }
        };
        let Some(store) = self.state.store.clone() else {
            self.set_error(i18n::text("custom-entry-store-required"));
            cx.notify();
            return;
        };
        match store.entry_revision(&entry) {
            Ok(revision) => {
                self.state.pending_confirmation =
                    Some(PendingConfirmation::Overwrite(OverwriteConfirmation {
                        entry,
                        revision,
                    }));
                self.state.focus.focus(window);
                cx.notify();
            }
            Err(Error::EntryNotFound) => self.start_entry_save(entry, None, cx),
            Err(error) => {
                self.set_error(i18n::core_error(&error));
                cx.notify();
            }
        }
    }

    fn start_entry_save(
        &mut self,
        entry: Entry,
        revision: Option<EntryRevision>,
        cx: &mut Context<Self>,
    ) {
        if self.state.saving.is_some() {
            return;
        }
        let pass_default = self.state.composer_mode == ComposerMode::PassDefault;
        let secret = if pass_default {
            None
        } else {
            Some(
                match Secret::from_bytes(Zeroizing::new(
                    self.state.composer_content.as_bytes().to_vec(),
                )) {
                    Ok(secret) => secret,
                    Err(error) => {
                        self.set_error(i18n::core_error(&error));
                        cx.notify();
                        return;
                    }
                },
            )
        };
        let gpg = match Gpg::new(&self.state.gpg) {
            Ok(gpg) => gpg,
            Err(error) => {
                self.set_error(i18n::core_error(&error));
                cx.notify();
                return;
            }
        };
        let Some(store) = self.state.store.clone() else {
            self.set_error(i18n::text("custom-entry-store-required"));
            cx.notify();
            return;
        };
        let kind = if revision.is_some() {
            SaveKind::Replace { pass_default }
        } else {
            SaveKind::Create { pass_default }
        };
        let status = OperationStatus::working(
            if pass_default {
                "status-generating-and-encrypting-entry"
            } else {
                "status-encrypting-new-entry"
            },
            if pass_default {
                "status-pass-generates-before-encryption"
            } else {
                "status-text-stays-in-memory-until-encryption"
            },
        );
        self.invalidate_store_change_scan();
        self.state.saving = Some(PendingSave::start(kind, status, move |cancel, progress| {
            if pass_default && revision.is_none() {
                let secret = gpg.generate_pass_default_entry(&store, &entry, cancel, progress)?;
                return Ok((entry, Some(secret)));
            }
            let secret = match secret {
                Some(secret) => secret,
                None => generate_pass_default_password()?,
            };
            if let Some(revision) = revision {
                if pass_default {
                    gpg.update_generated_entry_if_unchanged(
                        &store, &entry, &secret, &revision, cancel, progress,
                    )?;
                } else {
                    gpg.update_entry_if_unchanged(
                        &store, &entry, &secret, &revision, cancel, progress,
                    )?;
                }
            } else {
                gpg.create_entry(&store, &entry, &secret, cancel, progress)?;
            }
            Ok((entry, pass_default.then_some(secret)))
        }));
        self.clear_message();
        cx.notify();
    }

    pub(super) fn confirm_overwrite(&mut self, cx: &mut Context<Self>) {
        let Some(PendingConfirmation::Overwrite(pending)) = self.state.pending_confirmation.take()
        else {
            return;
        };
        self.start_entry_save(pending.entry, Some(pending.revision), cx);
    }
}
