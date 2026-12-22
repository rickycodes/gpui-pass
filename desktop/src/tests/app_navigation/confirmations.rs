use super::*;

#[gpui::test]
fn confirmations_replace_focused_forms_and_escape_restores_content(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_keystrokes("ctrl-f");
    let search = window
        .update(cx, |app, window, cx| {
            let search = app.state.input_bounds.unwrap().center();
            app.request_delete(window, cx);
            search
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("delete-confirmation").is_some());
    visual.simulate_click(search, gpui::Modifiers::default());
    window
        .update(cx, |app, window, _| {
            assert!(app.state.focus.is_focused(window))
        })
        .unwrap();
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("move-entry").is_some());
    window
        .update(cx, |app, window, _| {
            assert!(app.state.search_focus.is_focused(window))
        })
        .unwrap();

    visual.simulate_keystrokes("ctrl-n");
    window
        .update(cx, |app, window, cx| {
            app.select_composer_mode(ComposerMode::New, cx);
            app.replace_custom_entry_name(None, "top-level", cx);
            app.replace_composer_content(None, "draft", cx);
            app.save_entry(window, cx);
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("overwrite-confirmation").is_some());
    visual.simulate_keystrokes("ctrl-f");
    window
        .update(cx, |app, window, _| {
            assert!(app.state.focus.is_focused(window))
        })
        .unwrap();
    visual.simulate_keystrokes("backspace escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("footer-shortcut-search").is_some());
    window
        .update(cx, |app, window, _| {
            assert!(app.state.custom_entry_name_focus.is_focused(window));
            assert_eq!(app.active_screen(), Screen::Composer);
            assert_eq!(app.state.custom_entry_name, "top-level");
            assert_eq!(app.state.composer_content.as_str(), "draft");
        })
        .unwrap();
}

#[gpui::test]
fn tabs_cycle_inside_confirmation_and_restore_delete_without_revealing(
    cx: &mut gpui::TestAppContext,
) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_keystrokes("ctrl-f tab");
    window
        .update(cx, |app, window, _| {
            assert!(app.state.keyboard[FocusTarget::Sidebar].is_focused(window));
        })
        .unwrap();
    visual.simulate_keystrokes("shift-tab");
    window
        .update(cx, |app, window, cx| {
            assert!(app.state.search_focus.is_focused(window));
            app.state.keyboard[FocusTarget::Delete].focus(window, cx);
        })
        .unwrap();
    visual.run_until_parked();
    // GPUI's simulate_keystrokes sends key-down only. Native button clicks fire on release.
    let release = |key: &'static str| gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse(key).unwrap(),
    };
    visual.simulate_keystrokes("enter");
    visual.simulate_event(release("enter"));
    visual.run_until_parked();
    assert!(visual.debug_bounds("delete-confirmation").is_some());
    visual.simulate_keystrokes("tab");
    let focused = |cx: &mut gpui::TestAppContext| {
        window
            .update(cx, |_, window, cx| window.focused(cx).unwrap())
            .unwrap()
    };
    let cancel = focused(cx);
    visual.simulate_keystrokes("shift-tab");
    assert!(focused(cx) != cancel);
    visual.simulate_keystrokes("shift-tab");
    assert!(focused(cx) == cancel);
    visual.simulate_keystrokes("space");
    visual.simulate_event(release("space"));
    visual.run_until_parked();
    window
        .update(cx, |app, window, _| {
            assert_eq!(app.active_screen(), Screen::Entries);
            assert!(app.state.keyboard[FocusTarget::Delete].is_focused(window));
            assert!(app.state.reveal.is_none());
        })
        .unwrap();
}
