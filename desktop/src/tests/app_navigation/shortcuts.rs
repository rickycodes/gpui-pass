use super::*;

#[gpui::test]
fn ctrl_f_routes_card_status_and_new_entry_to_entries(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);

    window
        .update(cx, |app, window, cx| app.show_card_status(window, cx))
        .unwrap();
    cx.simulate_keystrokes(window.into(), "ctrl-f");
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.state.navigation.page(), Page::Entries);
            assert!(!app.state.navigation.composer_open());
        })
        .unwrap();

    window
        .update(cx, |app, window, cx| {
            app.show_card_status(window, cx);
            app.state.navigation.open_composer();
            app.state.custom_entry_name_focus.focus(window, cx);
            cx.notify();
        })
        .unwrap();
    cx.simulate_keystrokes(window.into(), "ctrl-f");
    window
        .update(cx, |app, window, _| {
            assert_eq!(app.state.navigation.page(), Page::Entries);
            assert!(!app.state.navigation.composer_open());
            assert!(app.state.search_focus.is_focused(window));
        })
        .unwrap();
}

#[gpui::test]
fn entry_only_shortcuts_are_inactive_on_other_views(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);

    window
        .update(cx, |app, _, cx| {
            let selected = app
                .state
                .entries
                .first()
                .cloned()
                .expect("demo store has entries");
            app.state.session.select(Some(selected));
            assert_eq!(app.active_screen(), Screen::Entries);
            cx.notify();
        })
        .unwrap();

    cx.simulate_keystrokes(window.into(), "enter");
    window
        .update(cx, |app, window, cx| {
            assert!(app.state.focus.is_focused(window));
            app.state.session.hide();
            app.state.reveal = None;
            app.show_card_status(window, cx);
            assert_eq!(app.active_screen(), Screen::CardStatus);
            assert!(!app.entries_shortcuts_available());
        })
        .unwrap();

    cx.simulate_keystrokes(window.into(), "ctrl-shift-c");
    cx.simulate_keystrokes(window.into(), "enter");
    cx.simulate_keystrokes(window.into(), "tab");
    window
        .update(cx, |app, window, cx| {
            let now = cx.background_executor().now();
            assert!(app.state.copy_pending.is_none());
            assert!(app.state.reveal.is_none());
            assert!(app.state.clipboard.remaining_seconds(now).is_none());
            assert!(app.state.session.revealed(now).is_none());
            assert!(!app.state.search_focus.is_focused(window));
        })
        .unwrap();

    window
        .update(cx, |app, window, cx| {
            app.state.navigation.open_composer();
            app.state.custom_entry_name_focus.focus(window, cx);
            cx.notify();
            assert_eq!(app.active_screen(), Screen::Composer);
        })
        .unwrap();
    cx.simulate_keystrokes(window.into(), "ctrl-shift-c");
    cx.simulate_keystrokes(window.into(), "enter");
    window
        .update(cx, |app, _, _| {
            assert!(app.state.copy_pending.is_none());
            assert!(app.state.reveal.is_none());
        })
        .unwrap();
}

#[gpui::test]
fn footer_shortcuts_follow_visible_view(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);

    let entries = open_demo_shortcut_view(cx, Screen::Entries, false);
    let mut entries = gpui::VisualTestContext::from_window(entries.into(), cx);
    entries.run_until_parked();
    assert!(entries.debug_bounds("footer-shortcut-search").is_some());
    assert!(entries.debug_bounds("footer-shortcut-browse").is_some());
    assert!(entries.debug_bounds("footer-shortcut-reveal").is_some());
    assert!(entries.debug_bounds("footer-shortcut-copy").is_some());
    assert!(entries.debug_bounds("footer-shortcut-refresh").is_some());
    assert!(entries.debug_bounds("footer-shortcut-hide").is_none());
    let revealed_entries = open_demo_shortcut_view(cx, Screen::Entries, true);
    let mut revealed_entries = gpui::VisualTestContext::from_window(revealed_entries.into(), cx);
    revealed_entries.run_until_parked();
    assert!(
        revealed_entries
            .debug_bounds("footer-shortcut-reveal")
            .is_none()
    );
    assert!(
        revealed_entries
            .debug_bounds("footer-shortcut-hide")
            .is_some()
    );
    assert!(
        revealed_entries
            .debug_bounds("footer-shortcut-copy")
            .is_some()
    );

    assert!(entries.debug_bounds("footer-shortcut-new-entry").is_none());

    let card_status = open_demo_shortcut_view(cx, Screen::CardStatus, false);
    let mut card_status = gpui::VisualTestContext::from_window(card_status.into(), cx);
    card_status.run_until_parked();
    assert!(card_status.debug_bounds("footer-shortcut-search").is_some());
    assert!(
        card_status
            .debug_bounds("footer-shortcut-refresh")
            .is_some()
    );
    assert!(card_status.debug_bounds("footer-shortcut-cancel").is_some());
    assert!(card_status.debug_bounds("footer-shortcut-back").is_none());
    assert!(card_status.debug_bounds("footer-shortcut-browse").is_none());
    assert!(card_status.debug_bounds("footer-shortcut-reveal").is_none());
    assert!(card_status.debug_bounds("footer-shortcut-copy").is_none());
    assert!(card_status.debug_bounds("footer-shortcut-hide").is_none());
    assert!(
        card_status
            .debug_bounds("footer-shortcut-new-entry")
            .is_none()
    );

    let composer = open_demo_shortcut_view(cx, Screen::Composer, false);
    let mut composer = gpui::VisualTestContext::from_window(composer.into(), cx);
    composer.run_until_parked();
    assert!(composer.debug_bounds("footer-shortcut-search").is_some());
    assert!(composer.debug_bounds("footer-shortcut-cancel").is_some());
    assert!(composer.debug_bounds("footer-shortcut-browse").is_none());
    assert!(composer.debug_bounds("footer-shortcut-reveal").is_none());
    assert!(composer.debug_bounds("footer-shortcut-copy").is_none());
    assert!(composer.debug_bounds("footer-shortcut-refresh").is_none());
    assert!(composer.debug_bounds("footer-shortcut-new-entry").is_none());
    assert!(composer.debug_bounds("footer-shortcut-back").is_none());
}

#[gpui::test]
fn escape_returns_from_composer_then_card_status(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);

    window
        .update(cx, |app, window, cx| {
            app.show_card_status(window, cx);
            app.state.navigation.open_composer();
            app.state.custom_entry_name_focus.focus(window, cx);
            cx.notify();
        })
        .unwrap();
    cx.simulate_keystrokes(window.into(), "escape");
    window
        .update(cx, |app, window, _| {
            assert!(!app.state.navigation.composer_open());
            assert_eq!(app.state.navigation.page(), Page::CardDetails);
            assert!(app.state.focus.is_focused(window));
        })
        .unwrap();

    cx.simulate_keystrokes(window.into(), "escape");
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.state.navigation.page(), Page::Entries);
        })
        .unwrap();
}

#[gpui::test]
fn horizontal_navigation_targets_the_immediate_parent_without_changing_selection(
    cx: &mut gpui::TestAppContext,
) {
    let (window, _directory) = open_test_store(cx);
    window
        .update(cx, |app, window, cx| {
            app.state
                .entries
                .push(Entry::from_relative_file("work/team/login.gpg").unwrap());
            app.filter(cx);
            app.toggle_folder("work", cx);
            app.toggle_folder("work/team", cx);
            app.navigate(1, cx);
            for delta in [1, 1, -1, -1, 1] {
                assert!(app.move_sidebar_horizontally(delta, window, cx));
                assert!(matches!(
                    &app.state.sidebar_rows[app.state.sidebar_cursor],
                    SidebarRow::Folder { path, .. } if path == "work/team"
                ));
                assert_eq!(app.state.folder_expanded("work/team"), delta > 0);
                assert!(app.state.folder_expanded("work"));
                assert_eq!(
                    app.state.session.selected().unwrap().name(),
                    "work/team/login"
                );
            }
            app.navigate(1, cx);
            app.move_sidebar_horizontally(-1, window, cx);
            assert!(!app.state.folder_expanded("work/team"));
            assert!(app.state.folder_expanded("work"));
        })
        .unwrap();
}

#[gpui::test]
fn path_search_reveals_collapsed_results_and_restores_browsing(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    window
        .update(cx, |app, _, cx| {
            app.toggle_folder("personal", cx);
            app.replace_search(None, "WORK/log", cx);
            assert_eq!(app.state.session.selected().unwrap().name(), "work/login");
            assert!(matches!(app.state.sidebar_rows.as_slice(), [
            SidebarRow::Folder { path, .. }, SidebarRow::Entry { .. }
        ] if path == "work"));
            assert_eq!(app.state.sidebar_cursor, 1);
            app.toggle_folder("work", cx);
            assert_eq!(app.state.sidebar_rows.len(), 1);
            app.replace_search(Some(0..8), "login work", cx);
            assert!(app.state.folder_expanded("work"));
            app.replace_search(Some(0..10), "personal/login", cx);
            assert!(app.state.sidebar_rows.is_empty());
            assert!(app.state.session.selected().is_none());
            app.replace_search(Some(0..14), "", cx);
            assert!(app.state.folder_expanded("personal"));
            assert!(!app.state.folder_expanded("work"));
            assert_eq!(app.state.filtered.len(), 3);
        })
        .unwrap();
}

#[gpui::test]
fn single_line_clicks_and_ime_agree_on_unicode_and_placeholders(cx: &mut gpui::TestAppContext) {
    use gpui::EntityInputHandler;

    for (screen, id) in [
        (Screen::Entries, "search-field"),
        (Screen::Composer, "custom-entry-name-field"),
    ] {
        let window = open_demo_shortcut_view(cx, screen, false);
        let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        let field = visual.debug_bounds(id).unwrap();
        visual.simulate_click(field.center(), gpui::Modifiers::default());
        window
            .update(cx, |app, window, cx| {
                assert_eq!(
                    app.character_index_for_point(field.center(), window, cx),
                    Some(0)
                );
            })
            .unwrap();
        visual.simulate_input("é𐐀abc");
        visual.run_until_parked();
        let after_pair = window
            .update(cx, |app, window, cx| {
                let start = app.bounds_for_range(0..0, field, window, cx).unwrap();
                let caret = app.bounds_for_range(3..3, field, window, cx).unwrap();
                assert!(caret.left() > start.left());
                assert_eq!(
                    app.character_index_for_point(caret.origin, window, cx),
                    Some(3)
                );
                gpui::point(caret.left(), field.center().y)
            })
            .unwrap();
        visual.simulate_click(after_pair, gpui::Modifiers::default());
        visual.simulate_input("X");
        window
            .update(cx, |app, _, _| {
                let value = if screen == Screen::Entries {
                    &app.state.query
                } else {
                    &app.state.custom_entry_name
                };
                assert_eq!(value, "é𐐀Xabc");
            })
            .unwrap();
    }
}
