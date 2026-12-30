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
