use super::*;

impl PassApp {
    pub(super) fn reset_composer_cursor(&mut self) {
        self.state.composer_content_selection =
            self.state.composer_content.len()..self.state.composer_content.len();
        self.state.composer_content_anchor = None;
        self.state.composer_content_cursor = self.state.composer_content.len();
        self.state.composer_content_marked = None;
        self.state.composer_content_bounds = None;
        self.state.editor_layout = None;
    }

    pub(super) fn clear_create_entry(&mut self) {
        self.state.custom_entry_name.zeroize();
        self.state.custom_entry_name_selection = 0..0;
        self.state.custom_entry_name_cursor = 0;
        self.state.custom_entry_name_anchor = None;
        self.state.custom_entry_name_marked = None;
        self.state.custom_entry_name_bounds = None;
        self.state.composer_content.zeroize();
        self.state.composer_mode = ComposerMode::New;
        self.reset_composer_cursor();
    }

    pub(super) fn open_create_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                self.set_error(error.to_string());
                cx.notify();
            }
        }
    }

    pub(super) fn close_composer(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn save_entry(&mut self, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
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
                self.set_error(error.to_string());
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
            Ok(_) => {
                self.state.confirming_overwrite = Some(OverwriteConfirmation { entry });
                cx.notify();
            }
            Err(Error::EntryNotFound) => self.start_entry_save(entry, None, cx),
            Err(error) => {
                self.set_error(error.to_string());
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
                        self.set_error(error.to_string());
                        cx.notify();
                        return;
                    }
                },
            )
        };
        let gpg = match Gpg::new(&self.state.gpg) {
            Ok(gpg) => gpg,
            Err(error) => {
                self.set_error(error.to_string());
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
            self.clear_create_entry();
            SaveKind::Replace { pass_default }
        } else {
            SaveKind::Create { pass_default }
        };
        let status = OperationStatus::working(
            if pass_default {
                "Generating and encrypting entry"
            } else {
                "Encrypting new entry"
            },
            if pass_default {
                "pass will generate the password before GnuPG encrypts it."
            } else {
                "Your text stays in memory until GnuPG encrypts it."
            },
        );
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
        let Some(pending) = self.state.confirming_overwrite.take() else {
            return;
        };
        let Some(store) = self.state.store.as_ref() else {
            self.set_error(i18n::text("custom-entry-store-required"));
            cx.notify();
            return;
        };
        let revision = match store.entry_revision(&pending.entry) {
            Ok(revision) => revision,
            Err(error) => {
                self.set_error(error.to_string());
                cx.notify();
                return;
            }
        };
        self.start_entry_save(pending.entry, Some(revision), cx);
    }
}
