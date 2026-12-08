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
        self.state.navigation.go_to(Page::CardDetails);
        self.state.focus.focus(window);
        cx.notify();
    }
    pub(crate) fn shortcut_view(&self) -> ShortcutView {
        if self.state.qr_source.is_some()
            || self.state.pending_confirmation.is_some()
            || self.state.move_dialog.is_some()
        {
            ShortcutView::Confirmation
        } else if self.state.onboarding.is_some() {
            ShortcutView::Onboarding
        } else if self.state.navigation.composer_open() {
            ShortcutView::Composer
        } else if self.state.navigation.page() == Page::CardDetails {
            ShortcutView::CardStatus
        } else {
            ShortcutView::Entries
        }
    }

    pub(crate) fn entries_shortcuts_available(&self) -> bool {
        self.shortcut_view() == ShortcutView::Entries
    }

    pub(crate) fn can_create_entry_shortcut(&self) -> bool {
        matches!(
            self.shortcut_view(),
            ShortcutView::Entries | ShortcutView::CardStatus
        ) && self.state.store.is_some()
            && !self.state.demo
            && !self.state.entry_edit.editing
    }

    pub(crate) fn can_refresh_shortcut(&self) -> bool {
        matches!(
            self.shortcut_view(),
            ShortcutView::Entries | ShortcutView::CardStatus
        ) && !self.state.entry_edit.editing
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
        if self.state.move_dialog.is_some() {
            let running = self
                .state
                .move_dialog
                .as_ref()
                .is_some_and(|dialog| dialog.pending.is_some());
            if running {
                if let Some(pending) = self
                    .state
                    .move_dialog
                    .as_ref()
                    .and_then(|dialog| dialog.pending.as_ref())
                {
                    pending.cancellation.cancel();
                }
            } else {
                self.state.move_dialog = None;
                self.state.custom_entry_name.zeroize();
                self.state.custom_entry_name_input.reset();
            }
            cx.notify();
            return;
        }
        if self.state.qr_source.is_some() {
            self.clear_qr();
            cx.notify();
            return;
        }
        if self.state.pending_confirmation.take().is_some() {
            cx.notify();
            return;
        }
        if self.state.navigation.composer_open() {
            self.close_composer(cx);
            return;
        }
        if self.state.entry_edit.editing {
            self.cancel_edit(cx);
            cx.notify();
            return;
        }
        if self.state.navigation.page() == Page::CardDetails {
            self.leave_card_status(cx);
            return;
        }
        self.state.session.hide();
        self.state.copy_pending = None;
        self.state.reveal = None;
        self.clear_message();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn ctrl_f_routes_card_status_and_new_entry_to_entries(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| app_actions::bind_keys(cx));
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
    cx.update(|cx| app_actions::bind_keys(cx));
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
            assert_eq!(app.shortcut_view(), ShortcutView::Entries);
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
            assert_eq!(app.shortcut_view(), ShortcutView::CardStatus);
            assert!(!app.entries_shortcuts_available());
        })
        .unwrap();

    cx.simulate_keystrokes(window.into(), "ctrl-shift-c");
    cx.simulate_keystrokes(window.into(), "enter");
    cx.simulate_keystrokes(window.into(), "tab");
    window
        .update(cx, |app, window, _| {
            assert!(app.state.copy_pending.is_none());
            assert!(app.state.reveal.is_none());
            assert!(
                app.state
                    .clipboard
                    .remaining_seconds(Instant::now())
                    .is_none()
            );
            assert!(app.state.session.revealed(Instant::now()).is_none());
            assert!(!app.state.search_focus.is_focused(window));
        })
        .unwrap();

    window
        .update(cx, |app, window, cx| {
            app.state.navigation.open_composer();
            app.state.custom_entry_name_focus.focus(window);
            cx.notify();
            assert_eq!(app.shortcut_view(), ShortcutView::Composer);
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
fn open_demo_shortcut_view(
    cx: &mut gpui::TestAppContext,
    view: ShortcutView,
    revealed: bool,
) -> gpui::AnyWindowHandle {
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
                let selected = app
                    .state
                    .entries
                    .first()
                    .cloned()
                    .expect("demo store has entries");
                if revealed {
                    let request = app.state.session.begin_reveal().unwrap();
                    let secret =
                        Secret::from_bytes(Zeroizing::new(b"demo secret".to_vec())).unwrap();
                    assert!(app.state.session.finish_reveal(
                        &request,
                        secret,
                        true,
                        Instant::now(),
                    ));
                }
                match view {
                    ShortcutView::Entries => {}
                    ShortcutView::CardStatus => app.show_card_status(window, cx),
                    ShortcutView::Composer => {
                        app.state.navigation.open_composer();
                        app.state.custom_entry_name_focus.focus(window);
                        cx.notify();
                    }
                    ShortcutView::Confirmation | ShortcutView::Onboarding => {
                        unreachable!("only visible shortcut views are opened here")
                    }
                }
                app
            })
        })
        .unwrap()
    })
    .into()
}

#[cfg(test)]
#[gpui::test]
fn footer_shortcuts_follow_visible_view(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| app_actions::bind_keys(cx));

    let entries = open_demo_shortcut_view(cx, ShortcutView::Entries, false);
    let mut entries = gpui::VisualTestContext::from_window(entries, cx);
    entries.run_until_parked();
    assert!(entries.debug_bounds("footer-shortcut-search").is_some());
    assert!(entries.debug_bounds("footer-shortcut-browse").is_some());
    assert!(entries.debug_bounds("footer-shortcut-reveal").is_some());
    assert!(entries.debug_bounds("footer-shortcut-copy").is_some());
    assert!(entries.debug_bounds("footer-shortcut-refresh").is_some());
    assert!(entries.debug_bounds("footer-shortcut-hide").is_none());
    let revealed_entries = open_demo_shortcut_view(cx, ShortcutView::Entries, true);
    let mut revealed_entries = gpui::VisualTestContext::from_window(revealed_entries, cx);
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

    let card_status = open_demo_shortcut_view(cx, ShortcutView::CardStatus, false);
    let mut card_status = gpui::VisualTestContext::from_window(card_status, cx);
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

    let composer = open_demo_shortcut_view(cx, ShortcutView::Composer, false);
    let mut composer = gpui::VisualTestContext::from_window(composer, cx);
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
    cx.update(|cx| app_actions::bind_keys(cx));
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
fn qr_modal_hides_entry_secret_and_expires(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| app_actions::bind_keys(cx));
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: true,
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
                cx.new(|cx| {
                    let mut app = PassApp::new(options, window, cx);
                    let request = app.state.session.begin_reveal().unwrap();
                    let secret =
                        Secret::from_bytes(Zeroizing::new(b"fictional QR test secret".to_vec()))
                            .unwrap();
                    assert!(app.state.session.finish_reveal(
                        &request,
                        secret,
                        true,
                        Instant::now(),
                    ));
                    app.show_entry_qr(window, cx);
                    app.state.notification = Some(TransientNotification {
                        message: "Touch your YubiKey".to_owned(),
                        kind: NotificationKind::Info,
                        expires_at: Instant::now() + Duration::from_secs(60),
                    });
                    assert_eq!(app.state.qr_source, Some(QrSource::Entry));
                    assert!(app.state.session.revealed(Instant::now()).is_none());
                    assert!(
                        app.state
                            .qr_image
                            .as_ref()
                            .is_some_and(|image| image.is_ok())
                    );
                    assert_eq!(app.state.qr_remaining_seconds, Some(60));
                    app
                })
            },
        )
        .unwrap()
    });

    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.state.qr_source, Some(QrSource::Entry));
            assert!(app.state.session.revealed(Instant::now()).is_none());
            assert!(app.state.session.selected().is_some());
        })
        .unwrap();
    assert!(visual.debug_bounds("footer-status").is_some());
    assert!(visual.debug_bounds("qr-code-panel").is_some());
    assert!(visual.debug_bounds("qr-code-image").is_some());
    assert!(visual.debug_bounds("qr-code-countdown").is_some());
    let underlying_qr_button = visual.debug_bounds("show-entry-qr").unwrap();
    let initial_deadline = window
        .update(cx, |app, _, _| app.state.qr_deadline.unwrap())
        .unwrap();
    visual.simulate_click(underlying_qr_button.center(), gpui::Modifiers::default());
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.state.qr_deadline, Some(initial_deadline));
            assert_eq!(app.state.qr_source, Some(QrSource::Entry));
        })
        .unwrap();

    window
        .update(cx, |app, _, cx| {
            app.state.qr_deadline = Some(Instant::now() + Duration::from_secs(59));
            app.tick(cx);
            assert_eq!(app.state.qr_remaining_seconds, Some(59));
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("qr-code-countdown").is_some());
    window
        .update(cx, |app, _, cx| {
            app.state.qr_deadline = Some(Instant::now() - Duration::from_secs(1));
            app.tick(cx);
            assert_eq!(app.state.qr_remaining_seconds, None);
            assert_eq!(app.state.qr_source, None);
            assert!(app.state.qr_image.is_none());
        })
        .unwrap();

    window
        .update(cx, |app, window, cx| {
            let request = app.state.session.begin_reveal().unwrap();
            let secret =
                Secret::from_bytes(Zeroizing::new(b"fictional QR test secret".to_vec())).unwrap();
            assert!(
                app.state
                    .session
                    .finish_reveal(&request, secret, true, Instant::now(),)
            );
            app.show_entry_qr(window, cx);
            assert!(app.state.session.revealed(Instant::now()).is_none());
        })
        .unwrap();

    cx.simulate_keystrokes(window.into(), "escape");
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.state.qr_source, None);
            assert!(app.state.session.revealed(Instant::now()).is_none());
        })
        .unwrap();
}
#[cfg(test)]
#[gpui::test]
fn qr_decryption_never_enters_visible_reveal_state(cx: &mut gpui::TestAppContext) {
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
            let request = app.state.session.begin_reveal().unwrap();
            let secret =
                Secret::from_bytes(Zeroizing::new(b"fictional QR test secret".to_vec())).unwrap();
            let (sender, receiver) = mpsc::sync_channel::<VersionedSecretResult>(1);
            app.state.qr_source = Some(QrSource::Entry);
            app.state.reveal = Some((request, receiver));
            app.set_window_active(false);

            assert!(app.state.session.is_pending());
            assert!(app.state.reveal.is_some());
            sender.send(Ok((secret, None))).unwrap();
            app.tick(cx);
            assert!(app.state.qr_image.is_none());
            assert!(app.state.reveal.is_some());

            app.set_window_active(true);
            app.tick(cx);

            assert!(app.state.session.revealed(Instant::now()).is_none());
            assert!(app.state.reveal.is_none());
            assert_eq!(app.state.qr_source, Some(QrSource::Entry));
            assert!(
                app.state
                    .qr_image
                    .as_ref()
                    .is_some_and(|image| image.is_ok())
            );
            assert!(app.state.qr_deadline.is_some());
        })
        .unwrap();
}
#[cfg(test)]
#[gpui::test]
fn move_picker_previews_destination_and_dismisses_with_escape(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| app_actions::bind_keys(cx));
    let store_path = std::env::temp_dir().join(format!(
        "gpui-pass-move-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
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
    let app_store_path = store_path.clone();
    let window = cx.update(|cx| {
        let bounds = Bounds::centered(None, size(px(1120.), px(780.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                let app_store_path = app_store_path.clone();
                cx.new(move |cx| {
                    let mut app = PassApp::new(options, window, cx);
                    let store = Store::open(&app_store_path).unwrap();
                    let source = Entry::from_relative_file("top-level.gpg").unwrap();
                    app.state.store = Some(store.clone());
                    app.state.entries = store.entries().unwrap();
                    app.filter(cx);
                    app.state.session.select(Some(source));
                    app
                })
            },
        )
        .unwrap()
    });
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let move_button = visual.debug_bounds("move-entry").unwrap();
    visual.simulate_click(move_button.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    assert!(visual.debug_bounds("move-entry-dialog").is_some());
    let destination = visual.debug_bounds("move-folder-personal").unwrap();
    visual.simulate_click(destination.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    window
        .update(cx, |app, _, _| {
            let dialog = app.state.move_dialog.as_ref().unwrap();
            assert_eq!(dialog.selected_folder.as_deref(), Some("personal"));
            assert!(dialog.pending.is_none());
            let expected_destination =
                super::move_operations::destination_entry("personal/top-level").unwrap();
            assert_eq!(
                expected_destination,
                Entry::from_relative_file("personal/top-level.gpg").unwrap()
            );
            assert!(!app.state.entries.contains(&expected_destination));
            assert_ne!(dialog.source, expected_destination);
            assert_eq!(app.state.custom_entry_name, "personal/top-level");
        })
        .unwrap();
    let name_field = visual.debug_bounds("move-entry-path-field").unwrap();
    visual.simulate_click(name_field.center(), gpui::Modifiers::default());
    window
        .update(cx, |app, _, cx| {
            let selection = 0..app.state.custom_entry_name.encode_utf16().count();
            app.replace_custom_entry_name(Some(selection), "new-folder/renamed", cx);
        })
        .unwrap();
    visual.run_until_parked();
    window
        .update(cx, |app, _, _| {
            let dialog = app.state.move_dialog.as_ref().unwrap();
            assert_eq!(app.state.custom_entry_name, "new-folder/renamed");
            assert!(dialog.selected_folder.is_none());
        })
        .unwrap();
    assert!(visual.debug_bounds("cancel-move-entry").is_some());
    assert!(visual.debug_bounds("confirm-move-entry").is_some());
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.shortcut_view(), ShortcutView::Confirmation);
            assert!(!app.entries_shortcuts_available());
        })
        .unwrap();
    visual.simulate_keystrokes("escape");
    window
        .update(cx, |app, _, _| {
            assert!(app.state.move_dialog.is_none());
            assert_eq!(app.shortcut_view(), ShortcutView::Entries);
        })
        .unwrap();
    std::fs::remove_dir_all(store_path).unwrap();
}
