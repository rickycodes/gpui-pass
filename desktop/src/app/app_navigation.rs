use super::*;

impl PassApp {
    pub(crate) fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
            return;
        }
        self.clear_qr();
        self.cancel_edit(cx);
        self.state
            .session
            .select(self.state.entries.get(index).cloned());
        self.state.reveal = None;
        self.state.copy_pending = None;
        self.clear_message();
        if let Some(position) = self.state.sidebar_rows.iter().position(
            |row| matches!(row, SidebarRow::Entry { index: row_index, .. } if *row_index == index),
        ) {
            self.state.sidebar_cursor = position;
        }
        cx.notify();
    }

    pub(crate) fn navigate(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.state.sidebar_scroll.cancel();
        if self.state.sidebar_rows.is_empty() {
            return;
        }
        let position = self
            .state
            .sidebar_cursor
            .min(self.state.sidebar_rows.len().saturating_sub(1));
        let next = (position as isize + delta).clamp(0, self.state.sidebar_rows.len() as isize - 1)
            as usize;
        self.state.sidebar_cursor = next;
        if let SidebarRow::Entry { index, .. } = self.state.sidebar_rows[next] {
            self.choose(index, cx);
        } else {
            cx.notify();
        }
        self.state
            .list_scroll
            .scroll_to_item(next, ScrollStrategy::Center);
    }

    pub(crate) fn show_card_status(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_screen() == Screen::Entries {
            self.state.keyboard.remember(window, cx);
        }
        self.state.navigation.go_to(Page::CardDetails);
        self.state.focus.focus(window);
        cx.notify();
    }

    pub(crate) fn leave_card_status(&mut self, cx: &mut Context<Self>) {
        self.state.device_verification.cancel();
        self.state.verification_state_seen = self.state.device_verification.state();
        self.state.verification_notification_until = None;
        self.state.navigation.go_to(Page::Entries);
        cx.notify();
    }

    pub(crate) fn active_screen(&self) -> Screen {
        if self.state.lock.locked() {
            return Screen::Locked;
        }
        if self.state.move_dialog.is_some() {
            Screen::MoveEntry
        } else if self.state.qr.is_open() {
            Screen::QrCode
        } else if self.state.pending_confirmation.is_some() {
            Screen::Confirmation
        } else if self.state.onboarding.is_some() {
            Screen::Onboarding
        } else if self.state.navigation.composer_open() {
            Screen::Composer
        } else {
            match self.state.navigation.page() {
                Page::CardDetails => Screen::CardStatus,
                Page::Entries => Screen::Entries,
            }
        }
    }

    pub(crate) fn entries_shortcuts_available(&self) -> bool {
        self.active_screen() == Screen::Entries
    }

    pub(crate) fn can_create_entry_shortcut(&self) -> bool {
        matches!(self.active_screen(), Screen::Entries | Screen::CardStatus)
            && self.state.store.is_some()
            && !self.state.demo
            && !self.state.entry_edit.editing
    }

    pub(crate) fn can_refresh_shortcut(&self) -> bool {
        matches!(self.active_screen(), Screen::Entries | Screen::CardStatus)
            && !self.state.entry_edit.editing
    }

    pub(crate) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.move_dialog.is_some() || self.state.onboarding.is_some() {
            return;
        }
        if self.state.navigation.composer_open() {
            self.close_composer(cx);
            if self.state.navigation.composer_open() {
                return;
            }
        }
        if self.state.navigation.page() == Page::CardDetails {
            self.leave_card_status(cx);
        }
        if self.state.navigation.page() == Page::Entries {
            self.state.search_focus.focus(window);
            self.state.selection = 0..self.state.query.len();
            cx.notify();
        }
    }

    pub(crate) fn hide(&mut self, cx: &mut Context<Self>) {
        match self.active_screen() {
            Screen::Locked => return self.cancel_unlock(cx),
            Screen::MoveEntry => return self.cancel_move_entry(cx),
            Screen::QrCode => self.clear_qr(),
            Screen::Confirmation => self.state.pending_confirmation = None,
            Screen::Composer => return self.close_composer(cx),
            Screen::CardStatus => return self.leave_card_status(cx),
            Screen::Entries if self.state.entry_edit.editing => self.cancel_edit(cx),
            Screen::Entries | Screen::Onboarding => {
                self.state.session.hide();
                self.state.copy_pending = None;
                self.state.reveal = None;
                self.clear_message();
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn ctrl_f_routes_card_status_and_new_entry_to_entries(cx: &mut gpui::TestAppContext) {
        cx.update(app_actions::bind_keys);
        let options = Options {
            store: None,
            gpg: PathBuf::from("/nonexistent/gpg"),
            demo: true,
            loading_demo: false,
            onboarding_demo: false,
        };
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), move |window, cx| {
                cx.new(|cx| PassApp::new(options, window, cx))
            })
            .unwrap()
        });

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
                app.state.custom_entry_name_focus.focus(window);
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
}
#[cfg(test)]
#[gpui::test]
fn entry_only_shortcuts_are_inactive_on_other_views(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: true,
        loading_demo: false,
        onboarding_demo: false,
    };
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), move |window, cx| {
            cx.new(|cx| PassApp::new(options, window, cx))
        })
        .unwrap()
    });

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
            app.state.custom_entry_name_focus.focus(window);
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
#[cfg(test)]
fn reveal_demo_entry(app: &mut PassApp, now: Instant) {
    let request = app.state.session.begin_reveal().unwrap();
    let secret = Secret::from_bytes(Zeroizing::new(b"demo secret".to_vec())).unwrap();
    assert!(app.state.session.finish_reveal(&request, secret, true, now));
}

#[cfg(test)]
fn open_demo_shortcut_view(
    cx: &mut gpui::TestAppContext,
    view: Screen,
    revealed: bool,
) -> gpui::WindowHandle<PassApp> {
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: true,
        loading_demo: false,
        onboarding_demo: false,
    };
    cx.update(|cx| {
        cx.open_window(Default::default(), move |window, cx| {
            cx.new(|cx| {
                let mut app = PassApp::new(options, window, cx);
                assert!(!app.state.entries.is_empty(), "demo store has entries");
                if revealed {
                    reveal_demo_entry(&mut app, cx.background_executor().now());
                }
                match view {
                    Screen::Entries => {}
                    Screen::QrCode => {
                        app.show_entry_qr(window, cx);
                        app.set_message("Touch your YubiKey".to_owned());
                    }
                    Screen::CardStatus => app.show_card_status(window, cx),
                    Screen::Composer => {
                        app.state.navigation.open_composer();
                        app.state.custom_entry_name_focus.focus(window);
                        cx.notify();
                    }
                    _ => {
                        unreachable!("only visible shortcut views are opened here")
                    }
                }
                app
            })
        })
        .unwrap()
    })
}

#[cfg(test)]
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
#[cfg(test)]
#[gpui::test]
fn escape_returns_from_composer_then_card_status(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: true,
        loading_demo: false,
        onboarding_demo: false,
    };
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), move |window, cx| {
            cx.new(|cx| PassApp::new(options, window, cx))
        })
        .unwrap()
    });

    window
        .update(cx, |app, window, cx| {
            app.show_card_status(window, cx);
            app.state.navigation.open_composer();
            app.state.custom_entry_name_focus.focus(window);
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
#[cfg(test)]
#[gpui::test]
fn qr_screen_hides_entry_secret_and_expires(cx: &mut gpui::TestAppContext) {
    cx.update(app_actions::bind_keys);
    let window = open_demo_shortcut_view(cx, Screen::QrCode, true);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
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

#[cfg(test)]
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
#[cfg(test)]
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
            app.set_window_active(false);

            assert!(app.state.session.is_pending());
            assert!(app.state.reveal.is_some());
            sender.send(Ok((secret, None))).unwrap();
            app.tick(cx);
            assert!(matches!(app.state.qr, QrState::PreparingEntry));
            assert!(app.state.reveal.is_some());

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
            app.set_window_active(false);
            assert!(!app.state.qr.is_open());
        })
        .unwrap();
}

#[cfg(test)]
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

#[cfg(test)]
fn open_test_store(
    cx: &mut gpui::TestAppContext,
) -> (gpui::WindowHandle<PassApp>, tempfile::TempDir) {
    cx.update(app_actions::bind_keys);
    let directory = tempfile::tempdir().unwrap();
    let store_path = directory.path();
    std::fs::create_dir_all(store_path.join("work")).unwrap();
    std::fs::create_dir_all(store_path.join("personal")).unwrap();
    std::fs::write(store_path.join("work/login.gpg"), b"ciphertext").unwrap();
    std::fs::write(store_path.join("personal/other.gpg"), b"ciphertext").unwrap();
    std::fs::write(store_path.join("top-level.gpg"), b"ciphertext").unwrap();
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: false,
        loading_demo: false,
        onboarding_demo: false,
    };
    let window = cx.update(|cx| {
        let bounds = Bounds::centered(None, size(px(1120.), px(780.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(move |cx| {
                    let mut app = PassApp::new(options, window, cx);
                    let store = Store::open(store_path).unwrap();
                    let source = Entry::from_relative_file("top-level.gpg").unwrap();
                    app.state.entries = store.entries().unwrap();
                    app.state.store = Some(store);
                    app.filter(cx);
                    app.state.session.select(Some(source));
                    app
                })
            },
        )
        .unwrap()
    });
    (window, directory)
}

#[cfg(test)]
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

#[cfg(test)]
#[gpui::test]
fn move_picker_previews_destination_and_dismisses_with_escape(cx: &mut gpui::TestAppContext) {
    let (window, _directory) = open_test_store(cx);
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let move_button = visual.debug_bounds("move-entry").unwrap();
    let search = window
        .update(cx, |app, _, _| app.state.input_bounds.unwrap().center())
        .unwrap();
    visual.simulate_click(move_button.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    assert!(visual.debug_bounds("move-entry-dialog").is_some());
    assert!(visual.debug_bounds("confirm-move-entry").is_none());
    visual.simulate_click(search, gpui::Modifiers::default());
    window
        .update(cx, |app, window, _| {
            assert!(app.state.focus.is_focused(window))
        })
        .unwrap();
    let name_field = visual.debug_bounds("move-entry-path-field").unwrap();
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
        assert!(
            visual.debug_bounds("confirm-move-entry").is_none(),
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
    assert!(visual.debug_bounds("cancel-move-entry").is_some());
    assert!(visual.debug_bounds("confirm-move-entry").is_some());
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

#[cfg(test)]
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
    assert!(visual.debug_bounds("confirm-move-entry").is_none());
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

#[cfg(test)]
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

#[cfg(test)]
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

#[cfg(test)]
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

#[cfg(test)]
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
        .update(cx, |app, window, _| {
            assert!(app.state.search_focus.is_focused(window));
            app.state.keyboard[FocusTarget::Delete].focus(window);
        })
        .unwrap();
    visual.run_until_parked();
    // GPUI's simulate_keystrokes sends key-down only. Native button clicks fire on release.
    let release = |key: &str| gpui::KeyUpEvent {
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
