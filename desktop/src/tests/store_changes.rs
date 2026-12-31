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
                    app.state.entry_edit.dirty = true;
                    app.state.entry_edit.revision = Some(revision);
                    app.state.composer_content = Zeroizing::new("unsaved edit".to_owned());
                }
            })
            .unwrap();
    }

    fn check_change(&self, cx: &mut gpui::TestAppContext, check: impl FnOnce(&PassApp, Instant)) {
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
        selection_after_external_scan(Some(&selected), &entries, &[0, 1], false),
        Some(&selected)
    );
}

#[test]
fn external_removal_selects_an_available_entry() {
    let entries = vec![entry("remaining")];
    assert_eq!(
        selection_after_external_scan(Some(&entry("removed")), &entries, &[0], false),
        Some(&entries[0])
    );
}

#[test]
fn external_removal_does_not_discard_an_active_edit() {
    let selected = entry("removed");
    let entries = vec![entry("remaining")];
    assert_eq!(
        selection_after_external_scan(Some(&selected), &entries, &[0], true),
        Some(&selected)
    );
}
