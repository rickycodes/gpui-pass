use super::*;

#[gpui::test]
fn qr_screen_hides_entry_secret_and_expires(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let window = open_demo_shortcut_view(cx, Screen::QrCode, true);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(940.), px(640.)));
    visual.run_until_parked();
    let panel = visual.debug_bounds("qr-code-panel").unwrap();
    assert!(panel.top() >= px(0.));
    assert!(panel.bottom() <= px(640. - Theme::default().spacing.chrome_height));
    window
        .update(cx, |app, _, cx| {
            assert_eq!(app.active_screen(), Screen::QrCode);
            assert!(
                app.state
                    .session
                    .revealed(cx.background_executor().now())
                    .is_none()
            );
            assert!(app.state.session.selected().is_some());
        })
        .unwrap();
    assert!(visual.debug_bounds("footer-status").is_some());
    assert!(visual.debug_bounds("qr-code-panel").is_some());
    assert!(visual.debug_bounds("qr-code-image").is_some());
    assert!(visual.debug_bounds("qr-code-countdown").is_some());
    assert!(visual.debug_bounds("show-entry-qr").is_none());

    window
        .update(cx, |app, _, cx| {
            let QrState::Entry(display, _) = &app.state.qr else {
                panic!("QR should be displayed")
            };
            assert_eq!(display.seconds, 60);
            let now = display.deadline - Duration::from_millis(58_500);
            assert!(app.state.qr.tick(now));
            assert!(matches!(&app.state.qr, QrState::Entry(display, _) if display.seconds == 59));
            cx.notify();
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("qr-code-countdown").is_some());
    window
        .update(cx, |app, _, cx| {
            let QrState::Entry(display, _) = &mut app.state.qr else {
                panic!("QR should be displayed")
            };
            display.deadline = cx.background_executor().now();
            app.tick(cx);
            assert!(!app.state.qr.is_open());
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("show-entry-qr").is_some());

    window
        .update(cx, |app, window, cx| {
            let now = cx.background_executor().now();
            reveal_demo_entry(app, now);
            app.show_entry_qr(window, cx);
            assert_eq!(app.active_screen(), Screen::QrCode);
            assert!(app.state.session.revealed(now).is_none());
        })
        .unwrap();
    cx.simulate_keystrokes(window.into(), "escape");
    window
        .update(cx, |app, _, cx| {
            assert!(!app.state.qr.is_open());
            assert!(
                app.state
                    .session
                    .revealed(cx.background_executor().now())
                    .is_none()
            );
        })
        .unwrap();
}

#[gpui::test]
fn oversized_composer_qr_expires_without_displaying_a_code(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Composer, false);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    window
        .update(cx, |app, window, cx| {
            app.select_composer_mode(ComposerMode::Memorable, cx);
            app.replace_composer_content(None, &"x".repeat(3000), cx);
            app.show_composer_qr(window, cx);
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("qr-code-too-large").is_some());
    assert!(visual.debug_bounds("qr-code-image").is_none());
    assert!(visual.debug_bounds("qr-code-countdown").is_none());
    window
        .update(cx, |app, _, _| {
            let QrState::Composer(display) = &app.state.qr else {
                panic!("oversized composer QR should be open")
            };
            let deadline = display.deadline;
            assert!(app.state.qr.tick(deadline));
            assert_eq!(app.active_screen(), Screen::Composer);
        })
        .unwrap();
}

#[gpui::test]
fn qr_decryption_never_enters_visible_reveal_state(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);
    window
        .update(cx, |app, _, cx| {
            let request = app.state.session.begin_reveal().unwrap();
            let secret =
                Secret::from_bytes(Zeroizing::new(b"fictional QR test secret".to_vec())).unwrap();
            let (sender, receiver) = mpsc::sync_channel::<VersionedSecretResult>(1);
            app.state.qr = QrState::PreparingEntry;
            app.state.reveal = Some((request, receiver));
            assert_eq!(app.active_screen(), Screen::Entries);
            app.set_window_active(false);

            assert!(app.state.session.is_pending());
            assert!(app.state.reveal.is_some());
            sender.send(Ok((secret, None))).unwrap();
            app.tick(cx);
            assert!(matches!(app.state.qr, QrState::PreparingEntry));
            assert!(app.state.reveal.is_some());
            assert_eq!(app.active_screen(), Screen::Entries);

            app.set_window_active(true);
            app.tick(cx);

            assert!(
                app.state
                    .session
                    .revealed(cx.background_executor().now())
                    .is_none()
            );
            assert!(app.state.reveal.is_none());
            assert!(matches!(&app.state.qr, QrState::Entry(display, _) if display.image.is_ok()));
            assert_eq!(app.active_screen(), Screen::QrCode);
            app.set_window_active(false);
            assert!(!app.state.qr.is_open());
        })
        .unwrap();
}

#[gpui::test]
fn pending_qr_can_be_cancelled_in_place_or_with_escape(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_accessibility_activation();
    visual.run_until_parked();
    let qr = visual.debug_bounds("show-entry-qr").unwrap();
    let reveal = visual.debug_bounds("reveal").unwrap();
    for escape in [false, true] {
        let (sender, receiver) = mpsc::sync_channel(1);
        window
            .update(cx, |app, _, cx| {
                let request = app.state.session.begin_reveal().unwrap();
                app.state.reveal = Some((request, receiver));
                app.state.qr = QrState::PreparingEntry;
                cx.notify();
            })
            .unwrap();
        visual.run_until_parked();
        assert!(visual.debug_bounds("qr-code-panel").is_none());
        assert_eq!(visual.debug_bounds("show-entry-qr"), Some(qr));
        assert_eq!(visual.debug_bounds("reveal"), Some(reveal));
        assert!(super::accessibility::button_clickable(
            &mut visual,
            "cancel"
        ));
        assert!(!super::accessibility::button_clickable(
            &mut visual,
            "reveal-password"
        ));
        if escape {
            visual.simulate_keystrokes("escape");
        } else {
            visual.simulate_click(qr.center(), gpui::Modifiers::default());
        }
        visual.run_until_parked();
        assert!(sender.send(Err(Error::DecryptionFailed)).is_err());
        window
            .update(cx, |app, _, _| {
                assert!(matches!(app.state.qr, QrState::Hidden));
                assert!(!app.state.session.is_pending());
            })
            .unwrap();
    }
}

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
fn card_not_ready_closes_preparing_qr_and_allows_retry(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);
    window
        .update(cx, |app, _, cx| {
            app.set_window_active(true);
            let request = app.state.session.begin_reveal().unwrap();
            let (sender, receiver) = mpsc::sync_channel(1);
            app.state.reveal = Some((request, receiver));
            app.state.qr = QrState::PreparingEntry;
            sender.send(Err(Error::CardNotReady)).unwrap();
            app.tick(cx);
            assert!(!app.state.qr.is_open());
            assert!(!app.state.session.is_pending());
            assert!(!app.state.foreground_card_active());
            let notice = app.state.notification.as_ref().unwrap();
            assert!(notice.kind == NotificationKind::Error);
            assert_eq!(notice.message, i18n::label("error-card-not-ready"));
            app.copy_selected(cx);
            app.tick(cx);
            assert!(app.state.clipboard.active());
        })
        .unwrap();
}

#[gpui::test]
fn disconnected_decryption_releases_the_session_and_allows_retry(cx: &mut gpui::TestAppContext) {
    let window = open_demo_shortcut_view(cx, Screen::Entries, false);
    window
        .update(cx, |app, _, cx| {
            app.set_window_active(true);
            let request = app.state.session.begin_reveal().unwrap();
            let (sender, receiver) = mpsc::sync_channel(1);
            app.state.reveal = Some((request, receiver));
            app.state.qr = QrState::PreparingEntry;
            app.tick(cx);
            assert!(app.state.session.is_pending());
            drop(sender);
            app.tick(cx);
            assert!(!app.state.session.is_pending());
            assert!(!app.state.qr.is_open());
            assert!(!app.state.foreground_crypto_active());
            app.copy_selected(cx);
            app.tick(cx);
            assert!(app.state.clipboard.active());
            assert!(
                app.state
                    .session
                    .revealed(cx.background_executor().now())
                    .is_none()
            );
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
