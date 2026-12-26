use super::*;

impl PassApp {
    fn can_switch_store(&mut self, cx: &mut Context<Self>) -> bool {
        if self.state.store_picker.is_some()
            || self.state.saving.is_some()
            || !matches!(self.active_screen(), Screen::Entries | Screen::Onboarding)
            || self
                .state
                .onboarding
                .as_ref()
                .is_some_and(|setup| setup.pending.is_some())
        {
            return false;
        }
        if self.state.entry_edit.editing {
            self.show_error(i18n::text("finish-edit-before-switching"), cx);
            return false;
        }
        true
    }

    fn apply_open_store_selection(&mut self, path: PathBuf, preview: bool, cx: &mut Context<Self>) {
        // The user can start another operation while the native picker is open.
        if !self.can_switch_store(cx) {
            return;
        }
        self.clear_store_context();
        self.state.onboarding_demo = false;
        self.state.demo = false;
        self.state.demo_empty_store = false;
        self.state.preview_store_load = preview;
        self.state.path = Some(path);
        self.refresh_store(!preview, cx);
    }

    pub(super) fn open_store(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_switch_store(cx) {
            return;
        }
        let preview = self.state.preview_store_load
            || self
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
        if self.state.store_picker.is_some() {
            return;
        }
        let label = i18n::text(prompt);
        window.activate_window();
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(label.clone().into()),
        });
        self.state.store_picker = Some(cx.spawn_in(window, async move |entity, cx| {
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
                app.state.store_picker = None;
                match result {
                    Ok(Some(path)) => on_selected(app, path, cx),
                    Ok(None) => {}
                    Err(()) => app.show_error(i18n::text("store-folder-picker-error"), cx),
                }
            });
        }));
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

#[cfg(test)]
mod tests {
    include!("../tests/store_picker.rs");
}
