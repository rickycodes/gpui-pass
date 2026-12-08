use super::*;
use notify::{RecursiveMode, Watcher};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

const STORE_CHANGE_RECOVERY_INTERVAL: Duration = Duration::from_secs(5 * 60);
const STORE_CHANGE_FALLBACK_INTERVAL: Duration = Duration::from_secs(10);
const STORE_CHANGE_DEBOUNCE: Duration = Duration::from_millis(200);
const STORE_WATCHER_RETRY_INTERVAL: Duration = Duration::from_secs(60);
fn create_store_change_watcher(path: &Path) -> notify::Result<StoreChangeWatcher> {
    let (sender, events) = mpsc::sync_channel(1);
    let failed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let callback_failed = Arc::clone(&failed);
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        let notify = match result {
            Ok(event) => event_affects_store(&event.kind, &event.paths),
            Err(_) => {
                callback_failed.store(true, Ordering::Release);
                true
            }
        };
        if notify {
            let _ = sender.try_send(());
        }
    })?;
    watcher.watch(path, RecursiveMode::Recursive)?;
    Ok(StoreChangeWatcher {
        _watcher: watcher,
        events,
        failed,
    })
}

impl PassApp {
    pub(crate) fn invalidate_store_change_scan(&mut self) {
        self.state.store_changes.invalidate_scan();
    }

    pub(super) fn poll_store_changes(&mut self, cx: &mut Context<Self>) {
        if self.state.store.is_none() {
            self.state.store_changes.reset();
            return;
        }
        if self.state.saving.is_some()
            || self.state.reveal.is_some()
            || self.state.copy_pending.is_some()
            || self.state.load.is_some()
            || self.state.store_picker_open
            || self.state.pending_confirmation.is_some()
            || self.state.move_dialog.is_some()
            || self.state.onboarding.is_some()
        {
            return;
        }

        let now = Instant::now();
        let watcher_failed = self
            .state
            .store_changes
            .watcher
            .as_ref()
            .is_some_and(|watcher| watcher.failed.load(Ordering::Acquire));
        let event = self
            .state
            .store_changes
            .watcher
            .as_ref()
            .map(|watcher| watcher.events.try_recv());
        if watcher_failed || matches!(event, Some(Err(mpsc::TryRecvError::Disconnected))) {
            self.fail_store_watcher();
        } else if matches!(event, Some(Ok(()))) {
            self.state.store_changes.pending_event_at = Some(now + STORE_CHANGE_DEBOUNCE);
        }

        if self.state.store_changes.watcher.is_none()
            && self
                .state
                .store_changes
                .watcher_retry_at
                .is_some_and(|retry_at| retry_at <= now)
            && let Some(path) = self
                .state
                .store
                .as_ref()
                .map(|store| store.root().to_path_buf())
        {
            self.start_store_change_watcher(path);
        }

        let completion = self
            .state
            .store_changes
            .scan
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match completion {
            Some(Ok(Ok(snapshot))) => {
                self.state.store_changes.scan = None;
                self.schedule_next_store_scan();
                self.apply_store_change_snapshot(snapshot, cx);
            }
            Some(Ok(Err(_))) | Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.state.store_changes.scan = None;
                self.schedule_next_store_scan();
                trace!("store.external_scan_failed");
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }

        if self.state.store_changes.scan.is_some() || !self.state.active {
            return;
        }
        let now = Instant::now();
        let event_due = self
            .state
            .store_changes
            .pending_event_at
            .is_some_and(|deadline| deadline <= now);
        let recovery_due = self
            .state
            .store_changes
            .next_scan_at
            .is_none_or(|deadline| deadline <= now);
        if event_due || recovery_due {
            self.start_store_change_scan();
        }
    }

    pub(super) fn start_store_change_watcher(&mut self, path: PathBuf) {
        match create_store_change_watcher(&path) {
            Ok(watcher) => {
                self.state.store_changes.watcher = Some(watcher);
                self.state.store_changes.watcher_retry_at = None;
                self.state.store_changes.pending_event_at = Some(Instant::now());
                self.state.store_changes.next_scan_at = Some(Instant::now());
            }
            Err(_) => self.fail_store_watcher(),
        }
    }

    fn fail_store_watcher(&mut self) {
        let now = Instant::now();
        self.state.store_changes.watcher = None;
        self.state.store_changes.watcher_retry_at = Some(now + STORE_WATCHER_RETRY_INTERVAL);
        self.state.store_changes.pending_event_at = Some(now);
        self.state.store_changes.next_scan_at = Some(now);
        trace!("store.watcher.failed");
    }

    fn schedule_next_store_scan(&mut self) {
        let interval = if self.state.store_changes.watcher.is_some() {
            STORE_CHANGE_RECOVERY_INTERVAL
        } else {
            STORE_CHANGE_FALLBACK_INTERVAL
        };
        self.state.store_changes.next_scan_at = Some(Instant::now() + interval);
    }

    fn start_store_change_scan(&mut self) {
        let Some(store) = self.state.store.clone() else {
            return;
        };
        let selected = self.state.session.selected().cloned();
        let (sender, receiver) = mpsc::sync_channel(1);
        self.state.store_changes.scan = Some(receiver);
        self.state.store_changes.next_scan_at = None;
        self.state.store_changes.pending_event_at = None;
        std::thread::spawn(move || {
            let result = store.entries().map(|entries| {
                let selected_revision = selected.map(|entry| {
                    let revision = store.entry_revision(&entry).ok();
                    (entry, revision)
                });
                StoreChangeSnapshot {
                    entries,
                    selected_revision,
                }
            });
            let _ = sender.send(result);
        });
    }

    fn apply_store_change_snapshot(
        &mut self,
        snapshot: StoreChangeSnapshot,
        cx: &mut Context<Self>,
    ) {
        let selected = self.state.session.selected().cloned();
        let selected_is_active = self.state.entry_edit.editing
            || self.state.session.revealed(Instant::now()).is_some()
            || (self.state.qr_source == Some(QrSource::Entry) && self.state.qr_revision.is_some());
        let selected_revision_changed =
            snapshot
                .selected_revision
                .as_ref()
                .is_some_and(|(entry, revision)| {
                    selected.as_ref() == Some(entry)
                        && selected_is_active
                        && (if self.state.entry_edit.editing {
                            self.state.entry_edit.revision
                        } else if self.state.qr_source == Some(QrSource::Entry) {
                            self.state.qr_revision
                        } else {
                            self.state.revealed_revision
                        }) != *revision
                });

        if selected_revision_changed {
            self.clear_qr();
            self.state.session.hide();
            self.state.reveal = None;
            self.state.revealed_revision = None;
            if self.state.entry_edit.editing {
                self.state.entry_edit.conflict = true;
            }
        }

        if self.state.entries == snapshot.entries {
            if selected_revision_changed {
                cx.notify();
            }
            return;
        }

        self.clear_qr();
        let filtered =
            super::app_sidebar::matching_entry_indices(&snapshot.entries, &self.state.query);
        let next_selected = selection_after_external_scan(
            selected.clone(),
            &snapshot.entries,
            &filtered,
            self.state.entry_edit.editing,
        );
        if next_selected != selected {
            self.state.session.select(next_selected);
            self.state.reveal = None;
            self.state.revealed_revision = None;
        }
        self.state.entries = snapshot.entries;
        self.state.filtered = filtered;
        self.state.sidebar_rows.clear();
        self.state.sidebar_cursor = 0;
        self.rebuild_sidebar_rows();
        self.state
            .list_scroll
            .scroll_to_item(self.state.sidebar_cursor, ScrollStrategy::Center);
        cx.notify();
    }
}
fn event_affects_store(kind: &notify::EventKind, paths: &[PathBuf]) -> bool {
    if matches!(kind, notify::EventKind::Access(_)) {
        return false;
    }
    paths.is_empty()
        || paths.iter().any(|path| {
            !path.components().any(|component| {
                matches!(
                    component,
                    std::path::Component::Normal(name)
                        if name == ".git" || name == ".extensions"
                )
            })
        })
}

fn selection_after_external_scan(
    selected: Option<Entry>,
    entries: &[Entry],
    filtered: &[usize],
    editing: bool,
) -> Option<Entry> {
    if let Some(selected) = selected {
        if editing || entries.iter().any(|entry| entry == &selected) {
            return Some(selected);
        }
    }
    filtered.first().map(|index| entries[*index].clone())
}

#[cfg(test)]
mod tests {
    use super::selection_after_external_scan;
    use crate::{Entry, Options, PassApp, Store};
    use gpui::AppContext;
    use gpui_pass_core::{EntryRevision, Secret};
    use std::path::PathBuf;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    use zeroize::Zeroizing;

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new(prefix: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "{prefix}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn watcher_events_ignore_internal_git_paths() {
        assert!(!super::event_affects_store(
            &notify::EventKind::Any,
            &[std::path::PathBuf::from("/store/.git/index")]
        ));
        assert!(super::event_affects_store(
            &notify::EventKind::Any,
            &[std::path::PathBuf::from("/store/Example.gpg")]
        ));
        assert!(super::event_affects_store(&notify::EventKind::Any, &[]));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn watcher_receives_store_file_changes() {
        let store = TempDirectory::new("gpui-pass-watch");
        let watcher = super::create_store_change_watcher(&store.0).unwrap();
        std::fs::write(store.0.join("new-entry.gpg"), b"ciphertext").unwrap();
        watcher
            .events
            .recv_timeout(Duration::from_secs(3))
            .expect("watcher should report a new store file");
    }

    struct TestStoreApp {
        window: gpui::WindowHandle<PassApp>,
        selected: Entry,
        revision: EntryRevision,
    }

    impl TestStoreApp {
        fn new(cx: &mut gpui::TestAppContext, directory: &TempDirectory) -> Self {
            std::fs::write(directory.0.join("z-existing.gpg"), b"ciphertext").unwrap();
            let store = Store::open(directory.0.clone()).unwrap();
            let entries = store.entries().unwrap();
            let selected = entries[0].clone();
            let revision = store.entry_revision(&selected).unwrap();
            let options = Options {
                store: None,
                gpg: PathBuf::from("/nonexistent/gpg"),
                demo: true,
                loading_demo: false,
                onboarding_demo: false,
            };

            let window = cx.update(|cx| {
                cx.open_window(Default::default(), move |window, cx| {
                    cx.new(|cx| PassApp::new(options, window, cx))
                })
                .unwrap()
            });
            let store_path = directory.0.clone();
            let initial_selection = selected.clone();
            window
                .update(cx, move |app, _, cx| {
                    app.state.active = true;
                    app.state.store = Some(store);
                    app.state.entries = entries;
                    app.filter(cx);
                    assert_eq!(app.state.session.selected(), Some(&initial_selection));
                    app.start_store_change_watcher(store_path);
                })
                .unwrap();

            let test_app = Self {
                window,
                selected,
                revision,
            };
            test_app.wait_until(
                cx,
                |app| {
                    app.state.store_changes.scan.is_none()
                        && app
                            .state
                            .store_changes
                            .next_scan_at
                            .is_some_and(|deadline| deadline > Instant::now())
                },
                "initial store scan should finish",
            );
            test_app
        }

        fn set_revealed(&self, cx: &mut gpui::TestAppContext, editing: bool) {
            let revision = self.revision;
            self.window
                .update(cx, move |app, _, _| {
                    let request = app.state.session.begin_reveal().unwrap();
                    let secret =
                        Secret::from_bytes(Zeroizing::new(b"original secret".to_vec())).unwrap();
                    assert!(app.state.session.finish_reveal(
                        &request,
                        secret,
                        true,
                        Instant::now(),
                    ));
                    app.state.revealed_revision = Some(revision);
                    if editing {
                        app.state.entry_edit.editing = true;
                        app.state.entry_edit.revision = Some(revision);
                        app.state.composer_content = Zeroizing::new("unsaved edit".to_owned());
                    }
                })
                .unwrap();
        }

        fn wait_until(
            &self,
            cx: &mut gpui::TestAppContext,
            predicate: impl Fn(&PassApp) -> bool,
            failure: &str,
        ) {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let ready = self
                    .window
                    .update(cx, |app, _, cx| {
                        app.poll_store_changes(cx);
                        predicate(app)
                    })
                    .unwrap();
                if ready {
                    return;
                }
                assert!(Instant::now() < deadline, "{failure}");
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        fn stop(&self, cx: &mut gpui::TestAppContext) {
            self.window
                .update(cx, |app, _, _| {
                    app.state.store_changes.reset();
                    app.state.store = None;
                })
                .unwrap();
        }
    }

    #[gpui::test]
    fn app_hides_revealed_secret_after_external_ciphertext_change(cx: &mut gpui::TestAppContext) {
        let directory = TempDirectory::new("gpui-pass-app-revealed-change");
        let app = TestStoreApp::new(cx, &directory);
        app.set_revealed(cx, false);
        std::fs::write(
            directory.0.join("z-existing.gpg"),
            b"replacement ciphertext",
        )
        .unwrap();

        app.wait_until(
            cx,
            |app| {
                app.state.session.revealed(Instant::now()).is_none()
                    && app.state.revealed_revision.is_none()
            },
            "external ciphertext changes should hide the revealed secret",
        );
        app.stop(cx);
    }

    #[gpui::test]
    fn app_flags_external_change_during_edit_without_losing_text(cx: &mut gpui::TestAppContext) {
        let directory = TempDirectory::new("gpui-pass-app-edit-conflict");
        let app = TestStoreApp::new(cx, &directory);
        app.set_revealed(cx, true);
        std::fs::write(
            directory.0.join("z-existing.gpg"),
            b"replacement ciphertext while editing",
        )
        .unwrap();

        app.wait_until(
            cx,
            |app| {
                app.state.entry_edit.conflict
                    && app.state.entry_edit.editing
                    && app.state.composer_content.as_str() == "unsaved edit"
                    && app.state.session.revealed(Instant::now()).is_none()
            },
            "external ciphertext changes should flag a conflict and preserve edits",
        );
        app.stop(cx);
    }

    #[gpui::test]
    fn app_preserves_draft_and_flags_conflict_after_external_delete(cx: &mut gpui::TestAppContext) {
        let directory = TempDirectory::new("gpui-pass-app-edit-delete");
        let app = TestStoreApp::new(cx, &directory);
        app.set_revealed(cx, true);
        let selected = app.selected.clone();
        std::fs::remove_file(directory.0.join("z-existing.gpg")).unwrap();

        app.wait_until(
            cx,
            move |view| {
                view.state.entry_edit.conflict
                    && view.state.entry_edit.editing
                    && view.state.composer_content.as_str() == "unsaved edit"
                    && view.state.session.selected() == Some(&selected)
                    && !view.state.entries.contains(&selected)
                    && view.state.session.revealed(Instant::now()).is_none()
            },
            "external deletion should preserve the draft and flag a conflict",
        );
        app.stop(cx);
    }

    #[gpui::test]
    fn app_refreshes_entries_after_external_store_write(cx: &mut gpui::TestAppContext) {
        let directory = TempDirectory::new("gpui-pass-app-store");
        let app = TestStoreApp::new(cx, &directory);
        std::fs::write(directory.0.join("a-added.gpg"), b"ciphertext").unwrap();

        let selected = app.selected.clone();
        app.wait_until(
            cx,
            move |view| {
                view.state.entries.len() == 2 && view.state.session.selected() == Some(&selected)
            },
            "external entries should appear while preserving selection",
        );
        app.stop(cx);
    }

    fn entry(name: &str) -> Entry {
        Entry::from_relative_file(format!("{name}.gpg")).unwrap()
    }

    #[test]
    fn external_additions_keep_the_current_selection() {
        let selected = entry("selected");
        let entries = vec![entry("added"), selected.clone()];
        assert_eq!(
            selection_after_external_scan(Some(selected.clone()), &entries, &[0, 1], false),
            Some(selected)
        );
    }

    #[test]
    fn external_removal_selects_an_available_entry() {
        let entries = vec![entry("remaining")];
        assert_eq!(
            selection_after_external_scan(Some(entry("removed")), &entries, &[0], false),
            Some(entry("remaining"))
        );
    }

    #[test]
    fn external_removal_does_not_discard_an_active_edit() {
        let selected = entry("removed");
        let entries = vec![entry("remaining")];
        assert_eq!(
            selection_after_external_scan(Some(selected.clone()), &entries, &[0], true),
            Some(selected)
        );
    }
}
