use super::accessibility::button_clickable;
use super::*;

#[gpui::test]
fn file_buttons_stay_put_and_ignore_clicks_during_entry_access(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let buttons = ["move-entry", "duplicate-entry", "delete-entry"];
    let original = buttons.map(|id| visual.debug_bounds(id).unwrap());
    let access = ["reveal", "copy-password", "show-entry-qr", "edit-entry"];
    let initial = access.map(|id| visual.debug_bounds(id).unwrap());
    visual.simulate_accessibility_activation();
    assert!(button_clickable(&mut visual, "reveal-password"));
    assert!(button_clickable(&mut visual, "copy-entry"));

    for (copying, retry) in [(true, original[0]), (false, original[1])] {
        let (_sender, receiver) = mpsc::sync_channel(1);
        window
            .update(cx, |app, _, cx| {
                if copying {
                    app.state.copy_pending = Some(PendingCopy {
                        entry: app.state.session.selected().unwrap().clone(),
                        worker: Worker {
                            receiver,
                            cancellation: Cancellation::default(),
                            progress: OperationProgress::new(OperationStatus::working(
                                "status-copying-entry",
                                "status-follow-prompt-for-copy",
                            )),
                        },
                    });
                } else {
                    app.state.session.begin_reveal().unwrap();
                }
                cx.notify();
            })
            .unwrap();
        visual.run_until_parked();
        assert_eq!(access.map(|id| visual.debug_bounds(id).unwrap()), initial);
        for label in ["edit-entry", "move-entry", "duplicate-entry", "delete"] {
            assert!(!button_clickable(&mut visual, label));
        }
        if copying {
            assert!(!button_clickable(&mut visual, "reveal-password"));
            assert!(!button_clickable(&mut visual, "copying-entry"));
            visual.simulate_click(initial[0].center(), gpui::Modifiers::default());
            visual.run_until_parked();
            window
                .update(cx, |app, _, _| {
                    assert!(app.state.copy_pending.is_some());
                    assert!(!app.state.session.is_pending());
                })
                .unwrap();
        } else {
            assert!(!button_clickable(&mut visual, "copy-entry"));
            assert!(button_clickable(&mut visual, "cancel"));
        }
        for (id, bounds) in buttons.into_iter().zip(original) {
            assert_eq!(visual.debug_bounds(id), Some(bounds));
            visual.simulate_click(bounds.center(), gpui::Modifiers::default());
            visual.run_until_parked();
            assert!(visual.debug_bounds("move-entry-dialog").is_none());
            assert!(visual.debug_bounds("delete-confirmation").is_none());
        }
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        assert_eq!(access.map(|id| visual.debug_bounds(id).unwrap()), initial);
        assert!(button_clickable(&mut visual, "reveal-password"));
        assert!(button_clickable(&mut visual, "copy-entry"));
        visual.simulate_click(original[2].center(), gpui::Modifiers::default());
        visual.run_until_parked();
        assert!(visual.debug_bounds("delete-confirmation").is_some());
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        visual.simulate_click(retry.center(), gpui::Modifiers::default());
        visual.run_until_parked();
        assert!(visual.debug_bounds("move-entry-dialog").is_some());
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
    }
}

#[gpui::test]
fn move_picker_previews_destination_and_dismisses_with_escape(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_resize(size(px(940.), px(640.)));
    visual.run_until_parked();
    let titlebar = visual.debug_bounds("titlebar").unwrap();
    let move_button = visual.debug_bounds("move-entry").unwrap();
    let search = visual.debug_bounds("search-field").unwrap().center();
    visual.simulate_click(move_button.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    let dialog = visual.debug_bounds("move-entry-dialog").unwrap();
    assert_eq!(visual.debug_bounds("titlebar"), Some(titlebar));
    assert!(dialog.top() >= titlebar.bottom());
    visual.simulate_accessibility_activation();
    let confirm = visual.debug_bounds("confirm-move-entry").unwrap();
    let cancel = visual.debug_bounds("cancel-move-entry").unwrap();
    assert!(!button_clickable(&mut visual, "move-entry-title"));
    visual.simulate_click(search, gpui::Modifiers::default());
    window
        .update(cx, |app, window, _| {
            assert!(app.state.focus.is_focused(window))
        })
        .unwrap();
    let name_field = visual.debug_bounds("move-entry-path-field").unwrap();
    let folders = visual.debug_bounds("move-folder-list").unwrap();
    visual.simulate_click(name_field.center(), gpui::Modifiers::default());
    // Replace the whole field at once (as with paste), without transient valid prefixes.
    for invalid in ["../outside", "personal/other", ""] {
        window
            .update(cx, |app, _, cx| {
                let end = app.state.custom_entry_name.encode_utf16().count();
                app.replace_custom_entry_name(Some(0..end), invalid, cx);
                assert_eq!(app.state.custom_entry_name, invalid);
            })
            .unwrap();
        visual.run_until_parked();
        assert_eq!(visual.debug_bounds("confirm-move-entry"), Some(confirm));
        assert_eq!(visual.debug_bounds("move-folder-list"), Some(folders));
        assert!(
            !button_clickable(&mut visual, "move-entry-title"),
            "unexpected confirmation for {invalid:?}"
        );
    }
    let destination = visual.debug_bounds("move-folder-personal").unwrap();
    visual.simulate_click(destination.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    window
        .update(cx, |app, _, _| {
            let dialog = app.state.move_dialog.as_ref().unwrap();
            assert!(dialog.pending.is_none());
            let expected_destination = dialog
                .destination(&app.state.custom_entry_name, &app.state.entries)
                .unwrap();
            assert_eq!(
                expected_destination,
                Entry::from_relative_file("personal/top-level.gpg").unwrap()
            );
            assert!(!app.state.entries.contains(&expected_destination));
            assert_ne!(dialog.source, expected_destination);
            assert_eq!(app.state.custom_entry_name, "personal/top-level");
        })
        .unwrap();
    visual.simulate_click(name_field.center(), gpui::Modifiers::default());
    visual.simulate_keystrokes("ctrl-a");
    visual.simulate_input("new-folder/renamed");
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.state.custom_entry_name, "new-folder/renamed");
        })
        .unwrap();
    assert_eq!(visual.debug_bounds("cancel-move-entry"), Some(cancel));
    assert_eq!(visual.debug_bounds("confirm-move-entry"), Some(confirm));
    assert!(button_clickable(&mut visual, "move-entry-title"));
    visual.simulate_click(destination.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    window
        .update(cx, |app, _, cx| {
            assert_eq!(app.state.custom_entry_name, "personal/renamed");
            app.select_move_folder(String::new(), cx);
            assert_eq!(app.state.custom_entry_name, "renamed");
        })
        .unwrap();
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.active_screen(), Screen::MoveEntry);
            assert!(!app.entries_shortcuts_available());
        })
        .unwrap();
    visual.simulate_keystrokes("escape");
    window
        .update(cx, |app, _, _| {
            assert!(app.state.move_dialog.is_none());
            assert!(app.state.custom_entry_name.is_empty());
            assert_eq!(app.state.custom_entry_name_input.selection, 0..0);
            assert_eq!(app.active_screen(), Screen::Entries);
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("move-entry").is_some());
}

#[gpui::test]
fn replacement_preserves_case_distinct_entries_and_nested_counts(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    window
        .update(cx, |app, _, cx| {
            for path in [
                "work/Team/login.gpg",
                "work/Team/Login.gpg",
                "work/Team/login.gpg",
            ] {
                let entry = Entry::from_relative_file(path).unwrap();
                let index = app.state.insert_entry(entry);
                assert_eq!(
                    app.state.entries[index].relative_file(),
                    std::path::Path::new(path)
                );
            }
            app.replace_search(None, "work", cx);
            assert_eq!(
                app.state
                    .filtered
                    .iter()
                    .map(|&i| app.state.entries[i].name())
                    .collect::<Vec<_>>(),
                ["work/login", "work/Team/Login", "work/Team/login"]
            );
            let folders = app
                .state
                .sidebar_rows
                .iter()
                .filter_map(|row| match row {
                    SidebarRow::Folder { path, count, .. } => Some((path.as_str(), *count)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(folders, [("work", 3), ("work/Team", 2)]);
        })
        .unwrap();
}

#[gpui::test]
fn duplicate_preserves_source_and_selects_the_copy(cx: &mut gpui::TestAppContext) {
    let (window, directory) = open_test_store(cx);
    std::fs::write(directory.path().join(".gpg-id"), "recipient\n").unwrap();
    window
        .update(cx, |app, _, _| {
            app.state.gpg = PathBuf::from("/usr/bin/false")
        })
        .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let button = visual.debug_bounds("duplicate-entry").unwrap();
    visual.simulate_click(button.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    visual.simulate_accessibility_activation();
    assert!(!button_clickable(&mut visual, "duplicate-entry-title"));
    let folder = visual.debug_bounds("move-folder-personal").unwrap();
    visual.simulate_click(folder.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    let confirm = visual.debug_bounds("confirm-move-entry").unwrap();
    visual.simulate_click(confirm.center(), gpui::Modifiers::default());
    window
        .update(cx, |app, _, cx| {
            let result = app
                .state
                .pending_move()
                .unwrap()
                .worker
                .receiver
                .recv_timeout(Duration::from_secs(3))
                .unwrap();
            app.finish_transfer(result, cx);
            let state = &app.state;
            assert!(state.notification.as_ref().unwrap().kind == NotificationKind::Success);
            assert_eq!(
                state.session.selected().unwrap().name(),
                "personal/top-level"
            );
            assert!(
                state
                    .entries
                    .iter()
                    .any(|entry| entry.name() == "top-level")
            );
            assert!(
                matches!(state.sidebar_rows[state.sidebar_cursor], SidebarRow::Entry {index, ..}
            if state.entries[index].name() == "personal/top-level")
            );
        })
        .unwrap();
    for path in ["top-level.gpg", "personal/top-level.gpg"] {
        assert_eq!(
            std::fs::read(directory.path().join(path)).unwrap(),
            b"ciphertext"
        );
    }
}
