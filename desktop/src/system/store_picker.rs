use super::*;

impl PassApp {
    fn apply_open_store_selection(&mut self, path: PathBuf, preview: bool, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
            return;
        }
        // Dropping the previous task prevents its completion from changing the new store.
        self.state.load = None;
        self.state.onboarding = None;
        self.clear_create_entry();
        self.state.onboarding_demo = false;
        self.state.demo = false;
        self.state.demo_empty_store = false;
        self.state.preview_store_load = preview;
        self.state.path = Some(path);
        self.refresh_store(!preview, cx);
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
        let generation = self.state.lock.generation;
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
                if app.state.lock.generation != generation {
                    return;
                }
                match result {
                    Ok(Some(path)) => on_selected(app, path, cx),
                    Ok(None) => {}
                    Err(()) => app.show_error(i18n::text("store-folder-picker-error"), cx),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(cx: &mut gpui::TestAppContext) -> gpui::WindowHandle<PassApp> {
        // Temporary store teardown can wake the app from the inotify thread.
        cx.background_executor.allow_parking();
        let options = Options {
            store: None,
            gpg: PathBuf::from("/nonexistent/gpg"),
            demo: false,
            loading_demo: false,
            onboarding_demo: true,
        };
        cx.add_window(|window, cx| PassApp::new(options, window, cx))
    }

    #[gpui::test]
    fn switching_before_completion_only_opens_the_latest_store(cx: &mut gpui::TestAppContext) {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        std::fs::write(first.path().join("old.gpg"), b"old").unwrap();
        std::fs::write(second.path().join("new.gpg"), b"new").unwrap();
        let window = preview(cx);
        window
            .update(cx, |app, _, cx| {
                app.apply_open_store_selection(first.path().into(), true, cx);
                app.apply_open_store_selection(second.path().into(), true, cx);
            })
            .unwrap();
        // Drain task completions without advancing the polling timer.
        cx.run_until_parked();
        window
            .update(cx, |app, _, _| {
                assert!(!app.store_is_loading());
                assert_eq!(
                    app.state.store.as_ref().unwrap().root(),
                    second.path().canonicalize().unwrap()
                );
                assert_eq!(app.state.session.selected().unwrap().name(), "new");
            })
            .unwrap();
    }

    #[gpui::test]
    fn failed_preview_can_retry_missing_and_empty_folders_safely(cx: &mut gpui::TestAppContext) {
        let file = tempfile::NamedTempFile::new().unwrap();
        let empty = tempfile::tempdir().unwrap();
        let missing = empty.path().join("missing");
        let window = preview(cx);
        for path in [file.path(), missing.as_path(), empty.path()] {
            window
                .update(cx, |app, _, cx| {
                    app.apply_open_store_selection(path.into(), true, cx);
                })
                .unwrap();
            cx.run_until_parked();
            window
                .update(cx, |app, _, _| {
                    assert!(!app.store_is_loading());
                    let setup = app.state.onboarding.as_ref().unwrap();
                    assert!(setup.preview);
                    assert_eq!(setup.path, path);
                    assert_eq!(
                        app.state
                            .notification
                            .as_ref()
                            .is_some_and(|n| n.kind == NotificationKind::Error),
                        path == file.path()
                    );
                })
                .unwrap();
        }
        assert!(!missing.exists());
        assert!(!empty.path().join(".gpg-id").exists());
    }
}
