use super::*;

// Deliver the worker result explicitly so both sides of the commit race are deterministic.
fn pending_save(
    app: &mut PassApp,
    kind: SaveKind,
) -> mpsc::SyncSender<Result<(Entry, Option<Secret>), Error>> {
    let (sender, receiver) = mpsc::sync_channel(1);
    app.state.saving = Some(PendingSave {
        kind,
        worker: Worker {
            cancellation: Cancellation::default(),
            progress: OperationProgress::new(OperationStatus::working(
                "status-preparing-entry-update",
                "status-updated-content-stays-in-memory-until-encryption",
            )),
            receiver,
        },
    });
    sender
}

#[gpui::test]
fn escape_after_publication_keeps_entry_without_copying_password(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes("ctrl-n");
    let sender = window
        .update(cx, |app, _, cx| {
            app.replace_custom_entry_name(None, "created", cx);
            pending_save(app, SaveKind::Create { pass_default: true })
        })
        .unwrap();
    visual.simulate_keystrokes("ctrl-f");
    window
        .update(cx, |app, _, _| {
            assert!(
                !app.state
                    .saving
                    .as_ref()
                    .unwrap()
                    .worker
                    .cancellation
                    .is_cancelled()
            );
        })
        .unwrap();
    visual.simulate_keystrokes("escape escape");
    window
        .update(cx, |app, _, cx| {
            assert_eq!(app.active_screen(), Screen::Composer);
            assert!(
                app.state
                    .saving
                    .as_ref()
                    .unwrap()
                    .worker
                    .cancellation
                    .is_cancelled()
            );
            let entry = Entry::from_relative_file("created.gpg").unwrap();
            let secret = Secret::from_bytes(Zeroizing::new(b"generated".to_vec())).unwrap();
            sender.send(Ok((entry.clone(), Some(secret)))).unwrap();
            app.tick(cx);
            assert_eq!(app.active_screen(), Screen::Entries);
            assert!(app.state.entries.contains(&entry));
            assert_eq!(app.state.session.selected(), Some(&entry));
            assert!(!app.state.clipboard.active());
            assert!(app.state.custom_entry_name.is_empty());
            assert_eq!(
                app.state.notification.as_ref().unwrap().message.as_str(),
                i18n::text("entry-saved-before-cancellation")
            );
        })
        .unwrap();
}

#[gpui::test]
fn cancelling_an_edit_waits_for_the_result_and_blocks_further_changes(
    cx: &mut gpui::TestAppContext,
) {
    let (window, _directory) = open_test_store(cx);
    let sender = window
        .update(cx, |app, window, cx| {
            reveal_demo_entry(app, Instant::now());
            app.begin_edit(cx);
            app.state.composer_content_focus.focus(window, cx);
            app.replace_composer_content(None, "updated ", cx);
            pending_save(app, SaveKind::Edit)
        })
        .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_input("not saved");
    let cancel = visual.debug_bounds("cancel-entry-edit").unwrap();
    visual.simulate_click(cancel.center(), gpui::Modifiers::default());
    window
        .update(cx, |app, _, cx| {
            assert!(app.state.entry_edit.editing);
            assert_eq!(app.state.composer_content.as_str(), "updated demo secret");
            assert!(
                app.state
                    .saving
                    .as_ref()
                    .unwrap()
                    .worker
                    .cancellation
                    .is_cancelled()
            );
            sender.send(Err(Error::Cancelled)).unwrap();
            app.tick(cx);
            assert!(!app.state.entry_edit.editing);
            assert!(app.state.composer_content.is_empty());
            assert!(app.state.notification.as_ref().unwrap().kind == NotificationKind::Info);
        })
        .unwrap();
}

#[gpui::test]
fn backing_out_of_a_replacement_does_not_mask_a_write_failure(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes("ctrl-n");
    let sender = window
        .update(cx, |app, _, cx| {
            app.replace_custom_entry_name(None, "top-level", cx);
            app.select_composer_mode(ComposerMode::Memorable, cx);
            app.replace_composer_content(None, "draft", cx);
            let sender = pending_save(
                app,
                SaveKind::Replace {
                    pass_default: false,
                },
            );
            app.replace_custom_entry_name(None, "changed", cx);
            app.generate_into_contents(cx);
            assert_eq!(app.state.custom_entry_name, "top-level");
            assert_eq!(app.state.composer_content.as_str(), "draft");
            sender
        })
        .unwrap();
    visual.run_until_parked();
    let back = visual.debug_bounds("close-composer").unwrap();
    visual.simulate_click(back.center(), gpui::Modifiers::default());
    window
        .update(cx, |app, _, cx| {
            sender.send(Err(Error::EntryConflict)).unwrap();
            app.tick(cx);
            assert_eq!(app.active_screen(), Screen::Entries);
            assert!(app.state.composer_content.is_empty());
            assert!(app.state.notification.as_ref().unwrap().kind == NotificationKind::Error);
        })
        .unwrap();
}
