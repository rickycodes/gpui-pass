use super::*;
use notify::{RecursiveMode, Watcher};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

const STORE_CHANGE_RECOVERY_INTERVAL: Duration = Duration::from_secs(5 * 60);
const STORE_CHANGE_FALLBACK_INTERVAL: Duration = Duration::from_secs(10);
const STORE_CHANGE_DEBOUNCE: Duration = Duration::from_millis(200);
const STORE_WATCHER_RETRY_INTERVAL: Duration = Duration::from_secs(60);
fn create_store_change_watcher(
    path: &Path,
    wake: async_channel::Sender<()>,
) -> notify::Result<StoreChangeWatcher> {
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
        if notify && sender.try_send(()).is_ok() {
            let _ = wake.try_send(());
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

    fn store_checks_paused(&self) -> bool {
        self.state.foreground_crypto_active()
            || self.state.load.is_some()
            || self.state.store_picker_open
            || self.state.pending_confirmation.is_some()
            || self.state.move_dialog.is_some()
            || self.state.onboarding.is_some()
    }

    pub(super) fn next_store_check(&self, now: Instant) -> Option<Instant> {
        if self.state.store.is_none() || self.store_checks_paused() {
            return None;
        }
        let changes = &self.state.store_changes;
        if changes.scan.is_some() {
            return Some(now + constants::ACTIVE_POLL_INTERVAL);
        }
        changes
            .watcher_retry_at
            .into_iter()
            .chain(self.store_scan_deadline(now))
            .min()
    }

    fn store_scan_deadline(&self, now: Instant) -> Option<Instant> {
        let changes = &self.state.store_changes;
        self.state.active.then(|| {
            let recovery = changes.next_scan_at.unwrap_or(now);
            changes
                .pending_event_at
                .map_or(recovery, |event| event.min(recovery))
        })
    }

    pub(super) fn poll_store_changes(&mut self, cx: &mut Context<Self>) {
        if self.state.store.is_none() {
            self.state.store_changes.reset();
            return;
        }

        let now = cx.background_executor().now();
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
            self.debounce_store_change(now);
        }
        if self.store_checks_paused() {
            return;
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
                self.apply_store_change_snapshot(snapshot, cx);
            }
            Some(Ok(Err(_))) | Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.schedule_next_store_scan(now);
                trace!("store.external_scan_failed");
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }

        if self.state.store_changes.scan.is_none()
            && self
                .store_scan_deadline(now)
                .is_some_and(|deadline| deadline <= now)
        {
            self.start_store_change_scan();
        }
    }

    pub(super) fn start_store_change_watcher(&mut self, path: PathBuf) {
        match create_store_change_watcher(&path, self.wake.clone()) {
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

    fn debounce_store_change(&mut self, now: Instant) {
        self.state.store_changes.pending_event_at = Some(now + STORE_CHANGE_DEBOUNCE);
    }

    fn schedule_next_store_scan(&mut self, now: Instant) {
        self.state.store_changes.scan = None;
        let interval = if self.state.store_changes.watcher.is_some() {
            STORE_CHANGE_RECOVERY_INTERVAL
        } else {
            STORE_CHANGE_FALLBACK_INTERVAL
        };
        self.state.store_changes.next_scan_at = Some(now + interval);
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
        let now = cx.background_executor().now();
        self.schedule_next_store_scan(now);
        let selected = self.state.session.selected().cloned();
        let selected_revision_changed =
            snapshot
                .selected_revision
                .as_ref()
                .is_some_and(|(entry, revision)| {
                    if selected.as_ref() != Some(entry) {
                        return false;
                    }
                    if self.state.entry_edit.editing {
                        self.state.entry_edit.revision != *revision
                    } else if let Some(qr_revision) = self.state.qr.entry_revision() {
                        Some(qr_revision) != *revision
                    } else {
                        self.state.session.revealed(now).is_some()
                            && self.state.revealed_revision != *revision
                    }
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
            super::app_sidebar::matching_entry_indices(&snapshot.entries, &self.state.search_terms);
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
    if let Some(selected) = selected
        && (editing || entries.iter().any(|entry| entry == &selected))
    {
        return Some(selected);
    }
    filtered.first().map(|index| entries[*index].clone())
}

#[cfg(test)]
mod tests {
    use super::{STORE_CHANGE_DEBOUNCE, selection_after_external_scan};
    use crate::{Entry, Options, PassApp, Store};
    use gpui_pass_core::{EntryRevision, Secret};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    use zeroize::Zeroizing;

    const EVENT_TIMEOUT: Duration = Duration::from_secs(5);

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
        let store = tempfile::tempdir().unwrap();
        let (wake, events) = async_channel::bounded(1);
        let watcher = super::create_store_change_watcher(store.path(), wake).unwrap();
        std::fs::write(store.path().join("new-entry.gpg"), b"ciphertext").unwrap();
        watcher
            .events
            .recv_timeout(EVENT_TIMEOUT)
            .expect("watcher should report a new store file");
        assert!(!watcher.failed.load(super::Ordering::Acquire));
        // The callback sends the wake signal after publishing the event.
        drop(watcher);
        assert!(events.recv_blocking().is_ok());
    }

    #[gpui::test]
    fn deferred_store_change_runs_on_reactivation(cx: &mut gpui::TestAppContext) {
        let store = TestStoreApp::new(cx);
        store
            .window
            .update(cx, |app, _, cx| {
                let now = cx.background_executor().now();
                app.state.active = false;
                app.debounce_store_change(now);
                assert_eq!(app.next_store_check(now), None);
                app.state.active = true;
                assert_eq!(app.next_store_check(now), Some(now + STORE_CHANGE_DEBOUNCE));
                app.state.active = false;
                cx.notify();
            })
            .unwrap();
        cx.background_executor.advance_clock(STORE_CHANGE_DEBOUNCE);
        store
            .window
            .update(cx, |app, _, cx| {
                assert!(app.state.store_changes.scan.is_none());
                app.state.active = true;
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        store
            .window
            .update(cx, |app, _, cx| {
                TestStoreApp::finish_scan(app, cx);
                let now = cx.background_executor().now();
                assert_eq!(
                    app.next_store_check(now),
                    Some(now + super::STORE_CHANGE_RECOVERY_INTERVAL)
                );
            })
            .unwrap();
    }

    struct TestStoreApp {
        window: gpui::WindowHandle<PassApp>,
        directory: tempfile::TempDir,
        selected: Entry,
        revision: EntryRevision,
    }

    impl TestStoreApp {
        fn new(cx: &mut gpui::TestAppContext) -> Self {
            // notify delivers real filesystem events from its own thread.
            cx.background_executor.allow_parking();
            let directory = tempfile::tempdir().unwrap();
            std::fs::write(directory.path().join("z-existing.gpg"), b"ciphertext").unwrap();
            let store = Store::open(directory.path()).unwrap();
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

            let window = cx.add_window(|window, cx| PassApp::new(options, window, cx));
            let store_path = directory.path().to_owned();
            window
                .update(cx, |app, _, cx| {
                    app.state.active = true;
                    app.state.store = Some(store);
                    app.state.entries = entries;
                    app.filter(cx);
                    assert_eq!(app.state.session.selected(), Some(&selected));
                    app.start_store_change_watcher(store_path);
                    app.start_store_change_scan();
                    Self::finish_scan(app, cx);
                })
                .unwrap();

            Self {
                directory,
                window,
                selected,
                revision,
            }
        }

        fn finish_scan(app: &mut PassApp, cx: &mut gpui::Context<PassApp>) {
            let snapshot = app
                .state
                .store_changes
                .scan
                .as_ref()
                .expect("scan should start")
                .recv_timeout(EVENT_TIMEOUT)
                .expect("scan should finish")
                .unwrap();
            app.apply_store_change_snapshot(snapshot, cx);
        }

        fn set_revealed(&self, cx: &mut gpui::TestAppContext, editing: bool) {
            let revision = self.revision;
            self.window
                .update(cx, move |app, _, cx| {
                    let request = app.state.session.begin_reveal().unwrap();
                    let secret =
                        Secret::from_bytes(Zeroizing::new(b"original secret".to_vec())).unwrap();
                    assert!(app.state.session.finish_reveal(
                        &request,
                        secret,
                        true,
                        cx.background_executor().now(),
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

        fn check_change(
            &self,
            cx: &mut gpui::TestAppContext,
            check: impl FnOnce(&PassApp, Instant),
        ) {
            self.window
                .update(cx, |app, _, cx| {
                    // A write can generate several notifications. Consume one real event
                    // and stop watching so duplicates cannot reset the debounce timer.
                    let watcher = app.state.store_changes.watcher.take().unwrap();
                    watcher
                        .events
                        .recv_timeout(EVENT_TIMEOUT)
                        .expect("store change event");
                    assert!(!watcher.failed.load(super::Ordering::Acquire));
                    app.debounce_store_change(cx.background_executor().now());
                    app.poll_store_changes(cx);
                    assert!(app.state.store_changes.scan.is_none());
                })
                .unwrap();
            cx.background_executor.advance_clock(STORE_CHANGE_DEBOUNCE);
            self.window
                .update(cx, |app, _, cx| {
                    // Advancing GPUI's clock may already have run the app's tick.
                    if app.state.store_changes.scan.is_none() {
                        app.poll_store_changes(cx);
                    }
                    Self::finish_scan(app, cx);
                    check(app, cx.background_executor().now());
                })
                .unwrap();
        }
    }

    #[gpui::test]
    fn app_hides_revealed_secret_after_external_ciphertext_change(cx: &mut gpui::TestAppContext) {
        let app = TestStoreApp::new(cx);
        app.set_revealed(cx, false);
        std::fs::write(
            app.directory.path().join("z-existing.gpg"),
            b"replacement ciphertext",
        )
        .unwrap();

        app.check_change(cx, |app, now| {
            assert!(app.state.session.revealed(now).is_none());
            assert!(app.state.revealed_revision.is_none());
        });
    }

    #[gpui::test]
    fn app_flags_external_change_during_edit_without_losing_text(cx: &mut gpui::TestAppContext) {
        let app = TestStoreApp::new(cx);
        app.set_revealed(cx, true);
        std::fs::write(
            app.directory.path().join("z-existing.gpg"),
            b"replacement ciphertext while editing",
        )
        .unwrap();

        app.check_change(cx, |app, now| {
            assert!(app.state.entry_edit.conflict);
            assert!(app.state.entry_edit.editing);
            assert_eq!(app.state.composer_content.as_str(), "unsaved edit");
            assert!(app.state.session.revealed(now).is_none());
        });
    }

    #[gpui::test]
    fn app_preserves_draft_and_flags_conflict_after_external_delete(cx: &mut gpui::TestAppContext) {
        let app = TestStoreApp::new(cx);
        app.set_revealed(cx, true);
        std::fs::remove_file(app.directory.path().join("z-existing.gpg")).unwrap();

        app.check_change(cx, |view, now| {
            assert!(view.state.entry_edit.conflict);
            assert!(view.state.entry_edit.editing);
            assert_eq!(view.state.composer_content.as_str(), "unsaved edit");
            assert_eq!(view.state.session.selected(), Some(&app.selected));
            assert!(!view.state.entries.contains(&app.selected));
            assert!(view.state.session.revealed(now).is_none());
        });
    }

    #[gpui::test]
    fn app_refreshes_entries_after_external_store_write(cx: &mut gpui::TestAppContext) {
        let app = TestStoreApp::new(cx);
        std::fs::write(app.directory.path().join("a-added.gpg"), b"ciphertext").unwrap();

        app.check_change(cx, |view, _| {
            assert_eq!(view.state.entries.len(), 2);
            assert_eq!(view.state.session.selected(), Some(&app.selected));
        });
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
