use super::*;

fn click(visual: &mut gpui::VisualTestContext, id: &'static str) {
    visual.run_until_parked();
    let bounds = visual
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"));
    visual.simulate_click(bounds.center(), gpui::Modifiers::default());
    visual.run_until_parked();
}

#[gpui::test]
fn reverting_restores_file_actions_and_discard_hides_without_moving_buttons(
    cx: &mut gpui::TestAppContext,
) {
    let (window, _directory) = open_test_store(cx);
    window
        .update(cx, |app, _, cx| {
            app.state.theme.font_size_offset = 3.;
            reveal_demo_entry(app, Instant::now());
            cx.notify();
        })
        .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(940.), px(640.)));
    click(&mut visual, "entry-editor-field");
    let hide = visual.debug_bounds("reveal").unwrap();
    assert!(visual.debug_bounds("save-entry-edit").is_none());
    visual.simulate_keystrokes("ctrl-a");
    visual.simulate_input("new value");
    visual.run_until_parked();
    let save = visual.debug_bounds("save-entry-edit").unwrap();
    assert_eq!(save.top(), hide.top());
    assert_eq!(
        save.right(),
        visual.debug_bounds("entry-editor-field").unwrap().right()
    );
    assert!(visual.debug_bounds("delete-entry").is_none());
    visual.simulate_keystrokes("ctrl-a");
    visual.simulate_input("demo secret");
    visual.run_until_parked();
    assert!(visual.debug_bounds("save-entry-edit").is_none());
    assert!(visual.debug_bounds("delete-entry").is_some());
    visual.simulate_keystrokes("shift-enter");
    visual.simulate_input("note");
    click(&mut visual, "reveal");
    assert_eq!(visual.debug_bounds("reveal"), Some(hide));
    let discard = visual.debug_bounds("discard-changes").unwrap();
    let question = visual.debug_bounds("unsaved-changes").unwrap();
    assert!(question.top() >= discard.bottom());
    assert!(question.bottom() <= px(640. - Theme::default().spacing.chrome_height));
    assert_eq!(
        discard.top(),
        visual.debug_bounds("keep-editing").unwrap().top()
    );
    click(&mut visual, "keep-editing");
    window
        .update(cx, |app, window, _| {
            assert!(app.state.composer_content_focus.is_focused(window));
            assert_eq!(app.state.composer_content.as_str(), "demo secret\nnote");
        })
        .unwrap();
    visual.simulate_keystrokes("escape");
    click(&mut visual, "discard-changes");
    window
        .update(cx, |app, _, _| {
            assert!(app.state.session.revealed(Instant::now()).is_none());
            assert!(app.state.composer_content.is_empty());
            assert!(app.state.composer_editor_layout.is_none());
        })
        .unwrap();
}

#[gpui::test]
fn copy_and_qr_use_the_draft_and_dismissal_preserves_it(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let window = open_demo_shortcut_view(cx, Screen::Entries, true);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "entry-editor-field");
    visual.simulate_keystrokes("ctrl-a");
    visual.simulate_input("different\nnotes");
    visual.simulate_keystrokes("ctrl-shift-c");
    window
        .update(cx, |_, _, cx| {
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().as_deref(),
                Some("different\nnotes")
            );
        })
        .unwrap();
    click(&mut visual, "show-entry-qr");
    window
        .update(cx, |app, _, _| {
            let QrState::Entry(display, _) = &app.state.qr else {
                panic!("expected entry QR")
            };
            assert_eq!(
                display.image.as_ref().unwrap().modules,
                QrCodeImage::for_entry("different").unwrap().modules
            );
            assert_eq!(
                Some(&display.deadline),
                app.state.session.reveal_deadline(&Instant::now())
            );
        })
        .unwrap();
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("save-entry-edit").is_some());
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.visible_entry(Instant::now()), Some("different\nnotes"))
        })
        .unwrap();
}

#[gpui::test]
fn navigation_waits_for_discard_and_replays_the_requested_destination(
    cx: &mut gpui::TestAppContext,
) {
    let (window, _directory) = open_test_store(cx);
    window
        .update(cx, |app, window, cx| {
            let original = app.state.session.selected().unwrap().clone();
            let index = app
                .state
                .entries
                .iter()
                .position(|entry| entry != &original)
                .unwrap();
            let target = app.state.entries[index].clone();
            for action in 0..6 {
                reveal_demo_entry(app, Instant::now());
                app.begin_edit(cx);
                app.replace_composer_content(None, "edited", cx);
                match action {
                    0 => app.refresh(cx),
                    1 => app.open_store(window, cx),
                    2 => app.show_card_status(window, cx),
                    3 => app.open_create_entry(window, cx),
                    4 => {
                        app.replace_search(None, "work", cx);
                    }
                    _ => app.choose(index, cx),
                }
                assert_eq!(app.active_screen(), Screen::Entries);
                assert!(app.state.entry_edit.pending_exit.is_some());
                assert!(app.state.query.is_empty());
                assert!(app.state.store_picker.is_none());
                assert_eq!(app.state.session.selected(), Some(&original));
                if action < 4 {
                    app.keep_editing(window, cx);
                    assert!(app.state.entry_edit.dirty);
                    app.cancel_edit(cx);
                } else {
                    app.discard_edit(window, cx);
                    assert!(app.state.composer_content.is_empty());
                    if action == 4 {
                        assert_eq!(app.state.query, "work");
                        app.replace_search(Some(0..4), "", cx);
                        app.state.session.select(Some(original.clone()));
                    }
                }
            }
            assert_eq!(app.state.session.selected(), Some(&target));
        })
        .unwrap();
}

#[gpui::test]
fn security_boundaries_clear_drafts_even_while_awaiting_discard(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);
    window
        .update(cx, |app, _, cx| {
            for deactivate in [false, true] {
                reveal_demo_entry(app, Instant::now());
                app.begin_edit(cx);
                app.replace_composer_content(None, "modified", cx);
                app.hide(cx);
                assert!(app.state.entry_edit.pending_exit.is_some());
                if deactivate {
                    app.set_window_active(false);
                } else {
                    app.state
                        .session
                        .record_edit(Instant::now() - gpui_pass_core::REVEAL_DURATION);
                    app.tick(cx);
                }
                assert!(app.state.entry_edit.pending_exit.is_none());
                assert!(app.state.composer_content.is_empty());
                assert!(app.visible_entry(Instant::now()).is_none());
            }
        })
        .unwrap();
}
