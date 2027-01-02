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
fn edit_actions_stay_put_across_simulated_worker_results(cx: &mut gpui::TestAppContext) {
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
            assert_eq!(visual.debug_bounds("save-entry-edit"), Some(save));
            assert!(accessibility::button_clickable(&mut visual, "save-changes"));
        }
    }
    assert!(visual.debug_bounds("save-entry-edit").is_none());
    assert!(accessibility::button_clickable(&mut visual, "move-entry"));
}

#[gpui::test]
fn long_error_text_fits_inside_footer(cx: &mut gpui::TestAppContext) {
    // GPUI's default test platform uses a no-op text system.
    let platform = gpui_platform::current_platform(true);
    let mut native = gpui::TestAppContext::build_with_text_system(
        cx.dispatcher.clone(),
        cx.test_function_name(),
        platform.text_system(),
    );
    let cx = &mut native;
    cx.text_system()
        .add_fonts(vec![Cow::Borrowed(include_bytes!(
            "../../../../assets/fonts/SpaceGrotesk.ttf"
        ))])
        .unwrap();
    cx.update(|cx| cx.set_global(TextProbe::default()));
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(940.), px(640.)));
    let error = i18n::core_error(&Error::RecipientUnavailable);
    window
        .update(cx, |app, _, cx| {
            app.state.theme.font_size_offset = 3.;
            app.show_error(error.clone(), cx);
        })
        .unwrap();
    visual.run_until_parked();
    let bar = visual.debug_bounds("footer-status").unwrap();
    let text = rendered_text(&mut visual);
    assert_eq!(text.text(), error);
    let bounds = text.bounds();
    let height = text.line_height() * text.wrapped_text().lines().count();
    assert!(
        bounds.top() >= bar.top() && bounds.top() + height <= bar.bottom(),
        "text {bounds:?} with height {height:?} outside {bar:?}"
    );
    for line in text.line_layouts() {
        assert!(line.width() > px(0.) && bounds.left() + line.width() <= bar.right());
    }
    cx.quit();
}

#[gpui::test]
fn keyboard_focus_keeps_sidebar_row_in_place(cx: &mut gpui::TestAppContext) {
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
    visual.simulate_keystrokes("tab");
    visual.run_until_parked();
    window
        .update(cx, |app, window, _| {
            assert!(app.state.keyboard[FocusTarget::Sidebar].is_focused(window));
        })
        .unwrap();
    assert_eq!(visual.debug_bounds("sidebar-row-0"), Some(row));
}

#[gpui::test]
fn selecting_long_nested_path_keeps_actions_in_place(cx: &mut gpui::TestAppContext) {
    let (window, directory) = open_test_store(cx);
    let folder = format!("team/{}folder", "long ".repeat(30));
    let name = format!("{folder}/{}entry", "long ".repeat(30));
    std::fs::create_dir_all(directory.path().join(&folder)).unwrap();
    std::fs::write(directory.path().join(format!("{name}.gpg")), b"ciphertext").unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(940.), px(640.)));
    window
        .update(cx, |app, _, cx| {
            app.state.theme.font_size_offset = 3.;
            app.state.entries = app.state.store.as_ref().unwrap().entries().unwrap();
            app.replace_search(None, "top-level", cx);
        })
        .unwrap();
    visual.run_until_parked();
    let actions = ["copy-password", "reveal", "show-entry-qr", "delete-entry"];
    let original = actions.map(|id| visual.debug_bounds(id).unwrap());
    visual.simulate_keystrokes("ctrl-f ctrl-a");
    visual.simulate_input("team");
    visual.run_until_parked();
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.state.session.selected().unwrap().name(), name);
        })
        .unwrap();
    assert!(visual.debug_bounds("sidebar-row-2").is_some());
    assert_eq!(actions.map(|id| visual.debug_bounds(id).unwrap()), original);
}

#[gpui::test]
fn clipboard_countdown_keeps_restore_in_reach_with_long_names(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(940.), px(640.)));
    cx.update(|cx| cx.set_global(TextProbe::default()));
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("previous".into()));
    window
        .update(cx, |app, _, cx| {
            app.set_window_active(true);
            app.state.theme.font_size_offset = 3.;
            let item = app.state.clipboard.copy(
                "fictional".into(),
                "long/path/".repeat(20),
                cx.read_from_clipboard(),
                cx.background_executor().now() + Duration::from_secs(11),
            );
            cx.write_to_clipboard(item);
            app.tick(cx);
        })
        .unwrap();
    let mut original = None;
    for (advance, seconds) in [(0, 11_i64), (2, 9), (8, 1)] {
        cx.background_executor
            .advance_clock(Duration::from_secs(advance));
        visual.run_until_parked();
        let mut args = FluentArgs::new();
        args.set("seconds", seconds);
        assert_eq!(
            rendered_text(&mut visual).text(),
            i18n::text_with_args("clipboard-restores-in", &args)
        );
        let restore = visual.debug_bounds("restore-clipboard-now").unwrap();
        assert!(restore.right() <= px(940.) && restore.bottom() <= px(640.));
        assert!(restore.top() >= px(640. - Theme::default().spacing.chrome_height));
        assert_eq!(*original.get_or_insert(restore), restore);
    }
    assert_eq!(
        cx.read_from_clipboard().unwrap().text().as_deref(),
        Some("fictional")
    );
    visual.simulate_click(original.unwrap().center(), gpui::Modifiers::default());
    visual.run_until_parked();
    assert_eq!(
        cx.read_from_clipboard().unwrap().text().as_deref(),
        Some("previous")
    );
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
