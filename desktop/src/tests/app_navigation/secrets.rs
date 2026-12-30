use super::*;

#[gpui::test]
fn copying_with_missing_gpg_reports_the_executable_not_the_store(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    window
        .update(cx, |app, _, cx| {
            app.copy_selected(cx);
            let notice = app.state.notification.as_ref().unwrap();
            assert!(notice.kind == NotificationKind::Error);
            assert_eq!(notice.message, i18n::label("error-invalid-gpg-executable"));
            assert!(app.state.copy_pending.is_none());
            assert!(!app.state.clipboard.active());
        })
        .unwrap();
}

#[gpui::test]
fn app_lock_blocks_shortcuts_and_drops_secrets(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let window = open_demo_shortcut_view(cx, Screen::Composer, true);
    window
        .update(cx, |app, _, _| {
            app.set_window_active(true);
            app.state.custom_entry_name.push_str("private");
            app.state.composer_content.push_str("draft");
            app.state.query.push_str("sensitive");
        })
        .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_keystrokes("ctrl-l");
    visual.run_until_parked();
    visual.simulate_keystrokes("escape ctrl-n ctrl-r");
    visual.run_until_parked();
    assert!(visual.debug_bounds("lock-screen").is_some());
    window
        .update(cx, |app, _, cx| {
            assert!(app.state.entries.is_empty());
            assert!(
                app.state
                    .session
                    .revealed(cx.background_executor().now())
                    .is_none()
            );
            assert!(app.state.composer_content.is_empty());
            assert!(app.state.custom_entry_name.is_empty());
            assert!(app.state.query.is_empty());
            assert!(!app.state.navigation.composer_open());
        })
        .unwrap();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.active_screen(), Screen::Entries);
            assert!(!app.state.entries.is_empty());
        })
        .unwrap();
}

#[gpui::test]
fn app_lock_idle_cancels_late_reveal(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);
    window
        .update(cx, |app, _, cx| {
            let request = app.state.session.begin_reveal().unwrap();
            let (sender, receiver) = mpsc::sync_channel(1);
            app.state.reveal = Some((request, receiver));
            app.state.lock.idle_timeout = Some(Duration::from_secs(5));
            app.record_activity(cx);
            app.tick(cx);
            assert_eq!(app.active_screen(), Screen::Entries);
            app.state.lock.last_input -= Duration::from_secs(5);
            app.tick(cx);
            assert_eq!(app.active_screen(), Screen::Locked);
            assert!(!app.state.session.is_pending());
            assert!(sender.send(Err(Error::Cancelled)).is_err());
        })
        .unwrap();
}

#[gpui::test]
fn idle_timer_yields_to_reveal_and_lock_deadlines(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);
    cx.run_until_parked();
    window
        .update(cx, |app, _, cx| {
            app.set_window_active(true);
            app.state.lock.idle_timeout = Some(Duration::from_millis(150));
            app.record_activity(cx);
            let request = app.state.session.begin_reveal().unwrap();
            let (sender, receiver) = mpsc::sync_channel(1);
            let secret = Secret::from_bytes(Zeroizing::new(b"demo secret".to_vec())).unwrap();
            sender.send(Ok((secret, None))).unwrap();
            app.state.reveal = Some((request, receiver));
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    cx.background_executor
        .advance_clock(constants::ACTIVE_POLL_INTERVAL);
    window
        .update(cx, |app, _, cx| {
            assert!(
                app.state
                    .session
                    .revealed(cx.background_executor().now())
                    .is_some()
            );
            cx.notify();
        })
        .unwrap();
    cx.background_executor
        .advance_clock(Duration::from_millis(50));
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.active_screen(), Screen::Locked);
        })
        .unwrap();
}
