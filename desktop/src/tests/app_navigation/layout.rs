use super::*;

#[gpui::test]
fn minimum_window_keeps_save_visible_across_composer_modes(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Composer, false);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(940.), px(640.)));
    for offset in [1., 3.] {
        let mut previous = None;
        for mode in [
            ComposerMode::PassDefault,
            ComposerMode::New,
            ComposerMode::Memorable,
        ] {
            window
                .update(cx, |app, _, cx| {
                    app.state.theme = Theme {
                        font_size_offset: offset,
                        ..Theme::default()
                    };
                    app.select_composer_mode(mode, cx);
                })
                .unwrap();
            visual.run_until_parked();
            let save = visual.debug_bounds("save-entry").unwrap();
            assert!(
                save.bottom() <= px(640. - Theme::default().spacing.chrome_height),
                "Save clipped: {save:?}"
            );
            let segments = ["mode-pass-default", "mode-new", "mode-memorable"]
                .map(|id| visual.debug_bounds(id).unwrap());
            if let Some(bounds) = previous.replace((segments, save)) {
                assert_eq!((segments, save), bounds);
            }
        }
    }
}

#[gpui::test]
fn minimum_window_keeps_setup_actions_above_footer(cx: &mut gpui::TestAppContext) {
    let options = Options {
        store: Some("/tmp/example".into()),
        gpg: "/nonexistent/gpg".into(),
        demo: false,
        loading_demo: false,
        onboarding_demo: true,
    };
    let window = cx.open_window(size(px(940.), px(640.)), |window, cx| {
        let mut app = PassApp::new(options, window, cx);
        app.state.theme = Theme {
            font_size_offset: 3.,
            ..Theme::default()
        };
        app
    });
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let initialize = visual.debug_bounds("onboarding-initialize").unwrap();
    assert!(initialize.bottom() <= px(640. - Theme::default().spacing.chrome_height));
}

#[gpui::test]
fn failed_save_preserves_actions_and_draft_until_successful_retry(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(940.), px(640.)));
    visual.simulate_accessibility_activation();
    window
        .update(cx, |app, _, cx| {
            app.state.theme.font_size_offset = 3.;
            app.set_window_active(true);
            cx.notify();
        })
        .unwrap();
    visual.run_until_parked();
    let ids = ["copy-password", "reveal", "show-entry-qr"];
    let original = ids.map(|id| visual.debug_bounds(id).unwrap());
    window
        .update(cx, |app, _, cx| {
            reveal_demo_entry(app, Instant::now());
            cx.notify();
        })
        .unwrap();
    visual.run_until_parked();
    let editor = visual.debug_bounds("entry-editor-field").unwrap();
    visual.simulate_click(editor.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    visual.simulate_keystrokes("ctrl-a");
    visual.simulate_input("retry draft");
    visual.run_until_parked();
    let save = visual.debug_bounds("save-entry-edit").unwrap();
    assert_eq!(ids.map(|id| visual.debug_bounds(id).unwrap()), original);
    for retry in [false, true] {
        let sender = window
            .update(cx, |app, _, cx| {
                let sender = writes::pending_save(app, SaveKind::Edit);
                app.clear_message();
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
        window
            .update(cx, |app, _, cx| {
                let result = if retry {
                    let entry = app.state.session.selected().unwrap().clone();
                    let revision = app
                        .state
                        .store
                        .as_ref()
                        .unwrap()
                        .entry_revision(&entry)
                        .unwrap();
                    Ok(SavedEntry::Edited {
                        entry,
                        revision,
                        secret: app.state.composer_secret().unwrap(),
                    })
                } else {
                    Err(Error::RecipientUnavailable)
                };
                sender.send(result).unwrap();
                app.tick(cx);
                assert_eq!(app.visible_entry(Instant::now()), Some("retry draft"));
            })
            .unwrap();
        visual.run_until_parked();
        assert_eq!(ids.map(|id| visual.debug_bounds(id).unwrap()), original);
        if !retry {
            let message = visual.debug_bounds("footer-message").unwrap();
            let bar = visual.debug_bounds("footer-status").unwrap();
            assert!(
                message.top() >= bar.top() && message.bottom() <= bar.bottom(),
                "{message:?} outside {bar:?}"
            );
            assert_eq!(visual.debug_bounds("save-entry-edit"), Some(save));
            assert!(accessibility::button_clickable(&mut visual, "save-changes"));
        }
    }
    assert!(visual.debug_bounds("save-entry-edit").is_none());
    assert!(accessibility::button_clickable(&mut visual, "move-entry"));
}

#[gpui::test]
fn long_paths_and_keyboard_focus_keep_rows_and_actions_in_place(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(940.), px(640.)));
    window
        .update(cx, |app, _, cx| {
            app.state.theme.font_size_offset = 3.;
            cx.notify();
        })
        .unwrap();
    visual.simulate_keystrokes("ctrl-f");
    visual.run_until_parked();
    let row = visual.debug_bounds("sidebar-row-0").unwrap();
    let actions = ["copy-password", "reveal", "show-entry-qr", "delete-entry"];
    let original = actions.map(|id| visual.debug_bounds(id).unwrap());
    visual.simulate_keystrokes("tab");
    visual.run_until_parked();
    window
        .update(cx, |app, window, cx| {
            assert!(app.state.keyboard[FocusTarget::Sidebar].is_focused(window));
            let path = format!(
                "team/{}/{}.gpg",
                "long folder ".repeat(12),
                "long entry ".repeat(12)
            );
            app.state
                .session
                .select(Some(Entry::from_relative_file(path).unwrap()));
            cx.notify();
        })
        .unwrap();
    visual.run_until_parked();
    assert_eq!(visual.debug_bounds("sidebar-row-0"), Some(row));
    assert_eq!(actions.map(|id| visual.debug_bounds(id).unwrap()), original);
}

#[gpui::test]
fn clipboard_countdown_keeps_restore_in_reach_with_long_names(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(940.), px(640.)));
    let mut original = None;
    for seconds in [45, 9, 1] {
        window
            .update(cx, |app, _, cx| {
                app.state.theme.font_size_offset = 3.;
                let item = app.state.clipboard.copy(
                    "fictional".into(),
                    "long/path/".repeat(20),
                    cx.read_from_clipboard(),
                    Instant::now() + Duration::from_secs(seconds),
                );
                cx.write_to_clipboard(item);
                cx.notify();
            })
            .unwrap();
        visual.run_until_parked();
        let restore = visual.debug_bounds("restore-clipboard-now").unwrap();
        assert!(restore.right() <= px(940.) && restore.bottom() <= px(640.));
        assert!(restore.top() >= px(640. - Theme::default().spacing.chrome_height));
        assert_eq!(*original.get_or_insert(restore), restore);
    }
    visual.simulate_click(original.unwrap().center(), gpui::Modifiers::default());
    visual.run_until_parked();
    assert!(visual.debug_bounds("restore-clipboard-now").is_none());
}

#[gpui::test]
fn revealing_multiline_entries_keeps_actions_in_place(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let original = visual.debug_bounds("reveal").unwrap();
    for text in [
        "fictional\nuser: sample\n",
        "one\ntwo\nthree\nfour\nfive\nsix\nseven",
    ] {
        window
            .update(cx, |app, _, cx| {
                let request = app.state.session.begin_reveal().unwrap();
                let secret = Secret::from_bytes(Zeroizing::new(text.as_bytes().to_vec())).unwrap();
                assert!(app.state.session.finish_reveal(
                    &request,
                    secret,
                    true,
                    cx.background_executor().now()
                ));
                cx.notify();
            })
            .unwrap();
        visual.run_until_parked();
        assert_eq!(visual.debug_bounds("reveal"), Some(original));
        window.update(cx, |app, _, cx| app.hide(cx)).unwrap();
    }
}
