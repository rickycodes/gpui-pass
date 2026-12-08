use super::*;

impl PassApp {
    pub(super) fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        if !self.state.entry_edit.editing {
            return;
        }
        let had_conflict = self.state.entry_edit.conflict;
        if let Some(save) = &self.state.saving
            && save.kind == SaveKind::Edit
        {
            save.cancellation.cancel();
        }
        self.state.entry_edit.editing = false;
        self.state.entry_edit.conflict = false;
        self.state.entry_edit.revision = None;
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

    pub(super) fn request_delete(&mut self, cx: &mut Context<Self>) {
        if self.state.saving.is_some()
            || self.state.pending_confirmation.is_some()
            || self.state.move_dialog.is_some()
        {
            return;
        }
        if let Some(entry) = self.state.session.selected().cloned() {
            self.clear_qr();
            self.state.session.hide();
            self.state.reveal = None;
            self.state.pending_confirmation = Some(PendingConfirmation::Delete(entry));
            cx.notify();
        }
    }

    pub(super) fn begin_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
            return;
        }
        self.clear_qr();
        let Some(secret) = self.state.session.revealed(Instant::now()) else {
            self.set_error(i18n::text("edit-entry-reveal-required"));
            cx.notify();
            return;
        };
        if !editor_input::supported(secret.expose()) {
            self.set_error(i18n::text("editor-limit"));
            cx.notify();
            return;
        }
        self.state.composer_content = Zeroizing::new(secret.expose().to_owned());
        let len = self.state.composer_content.len();
        self.state.composer_input.move_to_end(len);
        self.state.entry_edit.revision = self.state.revealed_revision;
        self.state.entry_edit.editing = true;
        self.state.entry_edit.conflict = false;
        self.state.composer_editor_layout = None;
        self.state.composer_content_focus.focus(window);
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
            Err(error) => {
                self.set_error(i18n::core_error(&error));
                cx.notify();
            }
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
            self.set_error(i18n::text("edit-entry-store-required"));
            cx.notify();
            return;
        };
        let Some(revision) = self.state.entry_edit.revision else {
            self.set_error(i18n::text("edit-entry-reopen-required"));
            cx.notify();
            return;
        };
        let secret = match Secret::from_bytes(Zeroizing::new(
            self.state.composer_content.as_bytes().to_vec(),
        )) {
            Ok(secret) => secret,
            Err(error) => {
                self.set_error(i18n::core_error(&error));
                cx.notify();
                return;
            }
        };
        let gpg = match Gpg::new(&self.state.gpg) {
            Ok(gpg) => gpg,
            Err(error) => {
                self.set_error(i18n::core_error(&error));
                cx.notify();
                return;
            }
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
        match result {
            Ok(()) => {
                self.clear_qr();
                self.state.session.hide();
                self.state.reveal = None;
                self.state.entries.retain(|existing| existing != &entry);
                self.filter(cx);
            }
            Err(error) => self.set_error(i18n::core_error(&error)),
        }
        cx.notify();
    }

    pub(super) fn delete_confirmation_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(PendingConfirmation::Delete(entry)) = self.state.pending_confirmation.as_ref()
        else {
            return div().into_any_element();
        };
        div()
            .id("delete-confirmation")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(self.state.theme.colors.background))
            .child(
                self.state
                    .theme
                    .panel()
                    .w(px(520.))
                    .max_w(px(520.))
                    .p(px(32.))
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(self.state.theme.label(i18n::text("remove-password-entry")))
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(entry.name().to_owned()),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(21.))
                            .text_color(rgb(self.state.theme.colors.muted))
                            .child(i18n::text("delete-entry-history-warning")),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(
                                self.state
                                    .theme
                                    .button("cancel-delete", i18n::text("cancel"), false)
                                    .on_click(cx.listener(|app, _, _, cx| {
                                        app.state.pending_confirmation = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                self.state
                                    .theme
                                    .destructive_button(
                                        "confirm-delete",
                                        i18n::text("delete-entry"),
                                    )
                                    .on_click(cx.listener(|app, _, _, cx| app.confirm_delete(cx))),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn copy_to_clipboard(
        &mut self,
        content: String,
        source: String,
        cx: &mut Context<Self>,
    ) {
        self.clear_qr();
        let timeout = std::env::var("PASSWORD_STORE_CLIP_TIME").ok();
        let deadline = clipboard::clipboard_deadline(Instant::now(), timeout.as_deref());
        let item = self
            .state
            .clipboard
            .copy(content, source, cx.read_from_clipboard(), deadline);
        cx.write_to_clipboard(item);
        self.state.clipboard_seconds = None;
        cx.notify();
    }

    pub(super) fn restore_pass_clipboard(&mut self, cx: &mut App) {
        self.clear_qr();
        if let Some(item) = self.state.clipboard.restore(cx.read_from_clipboard()) {
            cx.write_to_clipboard(item);
        }
    }

    pub(super) fn reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.focus.focus(window);
        if self.state.copy_pending.is_some()
            || self.state.device_verification.running()
            || self.state.session.is_pending()
            || !window.is_window_active()
        {
            return;
        }
        if self.state.session.revealed(Instant::now()).is_some() {
            self.hide(cx);
            return;
        }
        self.state.revealed_revision = None;
        let Some(request) = self.state.session.begin_reveal() else {
            return;
        };
        self.clear_message();
        let result = if self.state.demo {
            let secret =
                Secret::from_bytes(Zeroizing::new(constants::DEMO_SECRET.as_bytes().to_vec()));
            let (sender, receiver) = mpsc::sync_channel(1);
            let _ = sender.send(secret.map(|secret| (secret, None)));
            receiver
        } else {
            let gpg = match Gpg::new(&self.state.gpg) {
                Ok(gpg) => gpg,
                Err(error) => {
                    self.state.session.fail_reveal(&request);
                    self.clear_qr();
                    self.set_error(i18n::core_error(&error));
                    cx.notify();
                    return;
                }
            };
            let Some(store) = self.state.store.clone() else {
                self.state.session.fail_reveal(&request);
                self.clear_qr();
                return;
            };
            let entry = request.entry.clone();
            let cancel = request.cancellation.clone();
            let progress = request.progress.clone();
            let (sender, receiver) = mpsc::sync_channel(1);
            std::thread::spawn(move || {
                let _ = sender.send(
                    gpg.decrypt_with_revision(&store, &entry, &cancel, &progress)
                        .map(|(secret, revision)| (secret, Some(revision))),
                );
            });
            receiver
        };
        self.state.reveal = Some((request, result));
        cx.notify();
    }

    pub(super) fn copy_selected(&mut self, cx: &mut Context<Self>) {
        if self.state.copy_pending.is_some()
            || self.state.reveal.is_some()
            || self.state.saving.is_some()
            || self.state.device_verification.running()
        {
            return;
        }
        let Some(entry) = self.state.session.selected().cloned() else {
            return;
        };
        self.clear_message();
        if let Some(secret) = self.state.session.revealed(Instant::now()) {
            self.copy_to_clipboard(secret.expose().to_owned(), entry.name().to_owned(), cx);
            return;
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancellation = Cancellation::default();
        let progress = OperationProgress::new(OperationStatus::working(
            "status-copying-entry",
            "status-follow-prompt-for-copy",
        ));
        if self.state.demo {
            let secret =
                Secret::from_bytes(Zeroizing::new(constants::DEMO_SECRET.as_bytes().to_vec()));
            let _ = sender.send(secret);
        } else if let (Ok(gpg), Some(store)) = (Gpg::new(&self.state.gpg), self.state.store.clone())
        {
            let worker_entry = entry.clone();
            let worker_progress = progress.clone();
            let worker_cancel = cancellation.clone();
            std::thread::spawn(move || {
                let _ = sender.send(gpg.decrypt_with_progress(
                    &store,
                    &worker_entry,
                    &worker_cancel,
                    &worker_progress,
                ));
            });
            self.state.copy_pending = Some(PendingCopy {
                entry,
                progress,
                cancellation,
                receiver,
            });
            cx.notify();
            return;
        } else {
            self.set_error(i18n::text("copy-entry-store-required"));
            return;
        }
        self.state.copy_pending = Some(PendingCopy {
            entry,
            progress,
            cancellation,
            receiver,
        });
        cx.notify();
    }

    fn apply_open_store_selection(&mut self, path: PathBuf, preview: bool, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
            return;
        }
        self.state.load = None;
        self.state.onboarding = None;
        self.clear_create_entry();
        self.state.onboarding_demo = false;
        self.state.demo = false;
        self.state.demo_empty_store = false;
        self.state.preview_store_load = preview;
        self.state.persist_path_on_open = (!preview).then(|| path.clone());
        self.state.path = Some(path);
        self.refresh(cx);
    }

    pub(super) fn open_store(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.saving.is_some()
            || self
                .state
                .onboarding
                .as_ref()
                .is_some_and(|onboarding| onboarding.pending.is_some())
        {
            return;
        }
        let preview = self
            .state
            .onboarding
            .as_ref()
            .is_some_and(|onboarding| onboarding.preview);
        if !preview {
            self.hide(cx);
        }
        self.pick_store_folder("open-password-store", window, cx, move |app, path, cx| {
            app.apply_open_store_selection(path, preview, cx);
        });
    }

    pub(super) fn choose_store_location(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .state
            .onboarding
            .as_ref()
            .is_none_or(|onboarding| onboarding.pending.is_some())
        {
            return;
        }
        self.pick_store_folder("choose-store-location", window, cx, |app, path, cx| {
            if let Some(onboarding) = app.state.onboarding.as_mut() {
                onboarding.path = path;
                app.clear_message();
                cx.notify();
            }
        });
    }

    fn pick_store_folder(
        &mut self,
        prompt: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_selected: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        if self.state.store_picker_open {
            return;
        }
        self.state.store_picker_open = true;
        let label = i18n::text(prompt);
        window.activate_window();
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(label.clone().into()),
        });
        cx.spawn_in(window, async move |entity, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next().map(Some).ok_or(()),
                Ok(Ok(None)) => Ok(None),
                Ok(Err(_)) | Err(_) => {
                    #[cfg(target_os = "linux")]
                    {
                        cx.background_spawn(async move { pick_folder_with_zenity(&label) })
                            .await
                    }
                    #[cfg(not(target_os = "linux"))]
                    {
                        Err(())
                    }
                }
            };
            let _ = entity.update(cx, |app, cx| {
                app.state.store_picker_open = false;
                match result {
                    Ok(Some(path)) => on_selected(app, path, cx),
                    Ok(None) => {}
                    Err(()) => {
                        app.set_error(i18n::text("store-folder-picker-error"));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
}

#[cfg(target_os = "linux")]
fn pick_folder_with_zenity(title: &str) -> Result<Option<PathBuf>, ()> {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let child = Command::new("zenity")
        .args(["--file-selection", "--directory", "--title", title])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| ())?;
    let output = process_output::collect_without_timeout(child).map_err(|_| ())?;
    match output.status.code() {
        Some(0) => {
            let path = output.stdout.strip_suffix(b"\n").unwrap_or(&output.stdout);
            if path.is_empty() {
                return Err(());
            }
            Ok(Some(PathBuf::from(OsStr::from_bytes(path))))
        }
        Some(1) => Ok(None),
        _ => Err(()),
    }
}
