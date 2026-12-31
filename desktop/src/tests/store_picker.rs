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
fn lock_cancels_the_picker_even_if_unlocked_before_it_returns(cx: &mut gpui::TestAppContext) {
    let window = preview(cx);
    window
        .update(cx, |app, window, cx| {
            app.finish_onboarding_preview(cx);
            app.state.active = true;
            app.open_store(window, cx);
            assert!(app.state.store_picker.is_some());
            app.lock(cx);
            app.unlock(cx);
            assert!(!app.state.lock.locked());
            assert!(app.state.store_picker.is_none());
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |app, _, _| {
            assert!(app.state.demo);
            assert!(app.state.path.is_none());
            assert!(app.state.notification.is_none());
        })
        .unwrap();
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
fn switching_drops_old_requests_and_search_but_refresh_keeps_search(cx: &mut gpui::TestAppContext) {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    for root in [&first, &second] {
        std::fs::write(root.path().join("shared.gpg"), b"ciphertext").unwrap();
    }
    std::fs::write(second.path().join("other.gpg"), b"ciphertext").unwrap();
    let window = preview(cx);
    window
        .update(cx, |app, _, cx| {
            app.apply_open_store_selection(first.path().into(), true, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |app, _, cx| {
            app.state.query = "shared".into();
            app.filter(cx);
            let request = app.state.session.begin_reveal().unwrap();
            let cancel = request.cancellation.clone();
            let (sender, receiver) = mpsc::sync_channel(1);
            app.state.reveal = Some((request, receiver));
            app.refresh(cx);
            assert!(cancel.is_cancelled());
            assert!(sender.send(Err(Error::Cancelled)).is_err());
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |app, _, cx| {
            assert_eq!(app.state.query, "shared");
            let entry = app.state.session.selected().unwrap().clone();
            let (sender, receiver) = mpsc::sync_channel(1);
            let cancellation = Cancellation::default();
            app.state.copy_pending = Some(PendingCopy {
                entry,
                worker: Worker {
                    cancellation: cancellation.clone(),
                    progress: OperationProgress::new(OperationStatus::working(
                        "status-copying-entry",
                        "status-follow-prompt-for-copy",
                    )),
                    receiver,
                },
            });
            let (scan, result) = mpsc::sync_channel(1);
            app.state.store_changes.scan = Some(result);
            app.apply_open_store_selection(second.path().into(), true, cx);
            assert!(cancellation.is_cancelled());
            assert!(sender.send(Err(Error::Cancelled)).is_err());
            assert!(scan.send(Err(Error::Cancelled)).is_err());
            assert!(app.state.lock.policy.is_none());
            assert!(app.state.session.selected().is_none());
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |app, _, _| {
            assert!(app.state.query.is_empty());
            assert_eq!(app.state.filtered.len(), 2);
            assert!(!app.state.clipboard.active());
        })
        .unwrap();
}

#[gpui::test]
fn switch_cannot_discard_a_draft_or_retarget_a_move(cx: &mut gpui::TestAppContext) {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("entry.gpg"), b"ciphertext").unwrap();
    let window = preview(cx);
    window
        .update(cx, |app, _, cx| {
            app.apply_open_store_selection(root.path().into(), true, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |app, window, cx| {
            app.state.entry_edit.editing = true;
            app.state.entry_edit.dirty = true;
            app.state.composer_content.push_str("draft");
            app.open_store(window, cx);
            app.refresh(cx);
            assert!(app.state.store_picker.is_none());
            assert!(app.state.entry_edit.editing);
            assert_eq!(app.state.composer_content.as_str(), "draft");
            app.cancel_edit(cx);
            app.request_transfer(EntryTransfer::Move, window, cx);
            app.apply_open_store_selection(root.path().join("other"), true, cx);
            assert_eq!(app.active_screen(), Screen::MoveEntry);
            assert_eq!(app.state.path.as_deref(), Some(root.path()));
            assert_eq!(app.state.custom_entry_name, "entry");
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
