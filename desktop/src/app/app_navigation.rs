use super::*;

impl PassApp {
    pub(crate) fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
            return;
        }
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

    pub(crate) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hide(cx);
        if self.state.onboarding.is_some() || self.state.navigation.composer_open() {
            return;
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
            .update(cx, |app, _, _| {
                assert_eq!(app.state.navigation.page(), Page::Entries);
                assert!(!app.state.navigation.composer_open());
            })
            .unwrap();
    }
}
