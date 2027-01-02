use super::*;

// Deliver the worker result explicitly so both sides of the commit race are deterministic.
pub(super) fn pending_save(
    app: &mut PassApp,
    kind: SaveKind,
) -> mpsc::SyncSender<Result<SavedEntry, Error>> {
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
            sender
                .send(Ok(SavedEntry::Composed {
                    entry: entry.clone(),
                    generated: Some(secret),
                }))
                .unwrap();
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
fn saved_edit_becomes_the_new_baseline_without_reopening_a_hidden_entry(
    cx: &mut gpui::TestAppContext,
) {
    let (window, _directory) = open_test_store(cx);
    window
        .update(cx, |app, _, cx| {
            let entry = app.state.session.selected().unwrap().clone();
            let revision = app
                .state
                .store
                .as_ref()
                .unwrap()
                .entry_revision(&entry)
                .unwrap();
            for boundary in ["visible", "deactivate", "expire", "cancel"] {
                app.set_window_active(true);
                reveal_demo_entry(app, Instant::now());
                app.begin_edit(cx);
                app.replace_composer_content(None, "updated ", cx);
                let secret = app.state.composer_secret().unwrap();
                let sender = pending_save(app, SaveKind::Edit);
                match boundary {
                    "deactivate" => {
                        app.set_window_active(false);
                        app.set_window_active(true);
                    }
                    "expire" => {
                        app.state
                            .session
                            .record_edit(Instant::now() - gpui_pass_core::REVEAL_DURATION);
                    }
                    "cancel" => app.hide(cx),
                    _ => {
                        app.state
                            .session
                            .record_edit(Instant::now() - Duration::from_secs(20));
                    }
                }
                sender
                    .send(Ok(SavedEntry::Edited {
                        entry: entry.clone(),
                        revision,
                        secret,
                    }))
                    .unwrap();
                app.tick(cx);
                assert!(!app.state.entry_edit.dirty);
                assert!(app.state.saving.is_none());
                if boundary == "visible" {
                    assert_eq!(app.state.seconds, 30);
                    assert_eq!(app.state.entry_edit.revision, Some(revision));
                    assert_eq!(app.state.revealed_revision, Some(revision));
                    assert_eq!(
                        app.visible_entry(Instant::now()),
                        Some("updated demo secret")
                    );
                    assert!(app.can_modify_entry());
                    app.replace_composer_content(Some(0..8), "", cx);
                    assert!(app.state.entry_edit.dirty);
                    app.replace_composer_content(Some(0..0), "updated ", cx);
                    assert!(!app.state.entry_edit.dirty);
                    app.hide(cx);
                }
                assert!(app.visible_entry(Instant::now()).is_none());
                assert!(app.state.composer_content.is_empty());
            }
        })
        .unwrap();
}

#[gpui::test]
fn cancelling_an_edit_waits_for_the_result_and_blocks_further_changes(
    cx: &mut gpui::TestAppContext,
) {
    let (window, _directory) = open_test_store(cx);
    window
        .update(cx, |app, window, cx| {
            reveal_demo_entry(app, Instant::now());
            app.begin_edit(cx);
            app.state.composer_content_focus.focus(window, cx);
            app.replace_composer_content(None, "updated ", cx);
        })
        .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_accessibility_activation();
    visual.run_until_parked();
    let save = visual.debug_bounds("save-entry-edit").unwrap();
    let sender = window
        .update(cx, |app, _, cx| {
            let sender = pending_save(app, SaveKind::Edit);
            cx.notify();
            sender
        })
        .unwrap();
    visual.run_until_parked();
    assert_eq!(visual.debug_bounds("save-entry-edit"), Some(save));
    assert!(!accessibility::button_clickable(
        &mut visual,
        "save-changes"
    ));
    visual.simulate_input("not saved");
    visual.simulate_keystrokes("escape");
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
