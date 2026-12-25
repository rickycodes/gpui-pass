use super::*;

type StoreLoadResult = Result<Option<LoadedStore>, Error>;

struct LoadedStore {
    store: Store,
    entries: Vec<Entry>,
    policy: Result<Arc<gpui_pass_core::UnlockPolicy>, Error>,
    needs_setup: bool,
}

fn load_store(path: &std::path::Path) -> StoreLoadResult {
    let store = match Store::open(path) {
        Ok(store) => store,
        Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let entries = store.entries()?;
    let needs_setup = entries.is_empty() && !store.has_root_recipient_policy().unwrap_or(true);
    Ok(Some(LoadedStore {
        entries,
        needs_setup,
        policy: store.unlock_policy().map(Arc::new),
        store,
    }))
}

impl PassApp {
    pub(crate) fn new(options: Options, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = AppState::new(options, window, cx);
        let subscription = cx.observe_window_activation(window, |app, window, cx| {
            app.set_window_active(window.is_window_active());
            cx.notify();
        });
        state.search_focus.focus(window, cx);
        // A conditional control (e.g. Restore clipboard) can disappear while focused.
        cx.on_focus_lost(window, |app, window, cx| app.state.focus.focus(window, cx))
            .detach();
        let input = state.lock.idle_timeout.map(|_| {
            let handle = window.window_handle();
            let entity = cx.weak_entity();
            cx.intercept_keystrokes(move |_, window, cx| {
                if window.window_handle() == handle {
                    let _ = entity.update(cx, |app, cx| app.record_activity(cx));
                }
            })
        });
        let mut app = Self {
            state,
            _activation: subscription,
            _input: input,
        };
        cx.on_app_quit(|app, cx| {
            app.clear_qr();
            app.state.copy_pending = None;
            app.state.session.hide();
            app.state.device_verification.cancel();
            app.state.saving = None;
            app.restore_pass_clipboard(cx);
            async {}
        })
        .detach();
        cx.on_release(|app, cx| {
            app.state.copy_pending = None;
            app.state.saving = None;
            app.restore_pass_clipboard(cx);
        })
        .detach();
        app.refresh(cx);
        if !app.skips_external_services() {
            #[cfg(not(target_os = "linux"))]
            app.start_card_watcher();
            app.start_usb_card_watcher(cx);
            app.start_card_check();
        }
        cx.spawn(async move |entity, cx| {
            loop {
                let delay = entity
                    .update(cx, |app, _| app.tick_interval())
                    .unwrap_or(Duration::from_secs(2));
                cx.background_executor().timer(delay).await;
                if entity.update(cx, |app, cx| app.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        app
    }

    pub(crate) fn set_window_active(&mut self, active: bool) {
        self.state.active = active;
        if active {
            return;
        }

        // GPG pinentry may deactivate this window; retain only the pending QR request.
        let qr_decryption_pending = matches!(self.state.qr, QrState::PreparingEntry)
            && self.state.reveal.is_some()
            && self.state.session.is_pending();
        if !qr_decryption_pending {
            self.clear_qr();
            self.state.session.deactivate();
        }
    }

    pub(crate) fn skips_external_services(&self) -> bool {
        self.state.demo
            || self.state.onboarding_demo
            || self.state.preview_store_load
            || self
                .state
                .onboarding
                .as_ref()
                .is_some_and(|onboarding| onboarding.preview)
    }

    pub(crate) fn tick_interval(&self) -> Duration {
        if self.state.foreground_crypto_active()
            || self.state.card_probe_state.running()
            || self.state.card_probe_state.gpg.retry_at.is_some()
        {
            constants::ACTIVE_POLL_INTERVAL
        } else if cfg!(target_os = "linux")
            || self.state.gpg_card_watcher.watcher.is_some()
            || self.state.yubikey_usb_watcher.watcher.is_some()
        {
            // Drain hotplug events promptly and reconcile USB presence even if
            // a watcher stays alive without delivering a removal notification.
            constants::ACTIVE_POLL_INTERVAL
        } else if self.state.session.revealed(Instant::now()).is_some()
            || self.state.clipboard.active()
            || self.state.notification.is_some()
            || self.state.qr.is_open()
        {
            constants::UI_TIMER_INTERVAL
        } else {
            constants::IDLE_POLL_INTERVAL
        }
    }

    pub(crate) fn store_is_loading(&self) -> bool {
        self.state.load.is_some() || self.state.loading_demo
    }

    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_store(false, cx);
    }

    pub(crate) fn refresh_store(&mut self, remember_path: bool, cx: &mut Context<Self>) {
        self.clear_qr();
        if self.state.saving.is_some() || self.state.pending_move().is_some() {
            return;
        }
        if self.state.onboarding.is_some() {
            return;
        }
        self.state.store_changes.reset();
        self.cancel_edit(cx);
        self.state.clear_delete_confirmation();
        if self.state.load.is_some() {
            return;
        }
        self.state.session.select(None);
        self.state.copy_pending = None;
        self.state.reveal = None;
        self.clear_message();
        self.state.store = None;
        self.state.entries.clear();
        self.state.filtered.clear();
        self.state.sidebar_rows.clear();
        self.state.sidebar_cursor = 0;
        self.state.expanded_folders.clear();
        if self.state.loading_demo {
            cx.notify();
            return;
        }
        if self.state.onboarding_demo {
            let path = self
                .state
                .path
                .clone()
                .unwrap_or_else(|| PathBuf::from("~/.password-store"));
            self.open_onboarding(path, true, cx);
            return;
        }
        if self.state.demo {
            if !self.state.demo_empty_store {
                self.state.entries = constants::DEMO_ENTRIES
                    .iter()
                    .copied()
                    .map(|path| Entry::from_relative_file(path).expect("static demo path"))
                    .collect();
            }
            self.filter(cx);
        } else if let Some(path) = self.state.path.clone() {
            self.start_store_load(path, remember_path, cx);
        } else {
            self.set_error(i18n::core_error(&Error::MissingHome));
        }
        cx.notify();
    }

    fn start_store_load(&mut self, path: PathBuf, remember_path: bool, cx: &mut Context<Self>) {
        let scan = cx.background_spawn(async move {
            let result = load_store(&path);
            (path, result)
        });
        self.state.load = Some(cx.spawn(async move |entity, cx| {
            let result = scan.fallible().await;
            let _ = entity.update(cx, |app, cx| {
                app.finish_store_load(result, remember_path, cx)
            });
        }));
    }

    fn finish_store_load(
        &mut self,
        result: Option<(PathBuf, StoreLoadResult)>,
        remember_path: bool,
        cx: &mut Context<Self>,
    ) {
        self.state.load = None;
        let preview = std::mem::take(&mut self.state.preview_store_load);
        let Some((path, result)) = result else {
            if preview && let Some(path) = self.state.path.clone() {
                self.open_onboarding(path, true, cx);
            }
            return self.show_error(i18n::text("error-store-load-interrupted"), cx);
        };
        match result {
            Ok(Some(loaded)) => {
                self.state.lock.policy = Some(loaded.policy);
                self.state.lock.last_input = cx.background_executor().now();
                self.start_store_change_watcher(loaded.store.root().to_path_buf());
                self.state.store = Some(loaded.store);
                self.state.entries = loaded.entries;
                if loaded.needs_setup {
                    self.open_onboarding(path.clone(), preview, cx);
                } else {
                    self.filter(cx);
                }
                if remember_path {
                    self.persist_store_path(&path, "opened-store-location-save-failed");
                }
            }
            Ok(None) => self.open_onboarding(path, preview, cx),
            Err(error) => {
                if preview {
                    self.open_onboarding(path, true, cx);
                }
                self.set_error(i18n::core_error(&error));
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn interrupted_load_releases_spinner_and_preserves_preview(cx: &mut gpui::TestAppContext) {
        let options = Options {
            store: Some(PathBuf::from("/example")),
            gpg: PathBuf::from("/nonexistent/gpg"),
            demo: true,
            loading_demo: false,
            onboarding_demo: false,
        };
        let window = cx.add_window(|window, cx| PassApp::new(options, window, cx));
        window
            .update(cx, |app, _, cx| {
                app.state.demo = false;
                app.state.preview_store_load = true;
                app.refresh(cx);
                assert!(app.store_is_loading());
                app.finish_store_load(None, false, cx);
                assert!(!app.store_is_loading());
                assert!(app.state.onboarding.as_ref().unwrap().preview);
                assert!(app.state.notification.as_ref().unwrap().kind == NotificationKind::Error);
            })
            .unwrap();
    }
}
