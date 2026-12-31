use super::*;

impl PassApp {
    pub(crate) fn defer_edit_exit(&mut self, exit: EditExit, cx: &mut Context<Self>) -> bool {
        if !self.state.entry_edit.dirty {
            return false;
        }
        if self.state.saving.is_some() {
            return true;
        }
        self.state.entry_edit.pending_exit = Some(exit);
        cx.notify();
        true
    }

    pub(crate) fn keep_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.entry_edit.pending_exit = None;
        self.state.composer_content_focus.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn discard_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
            return;
        }
        let Some(exit) = self.state.entry_edit.pending_exit.take() else {
            return;
        };
        self.cancel_edit(cx);
        self.state.focus.focus(window, cx);
        match exit {
            EditExit::Hide => {}
            EditExit::Choose(entry) => {
                if let Some(index) = self.state.entries.iter().position(|item| *item == entry) {
                    self.choose(index, cx);
                    self.focus_sidebar(window, cx);
                }
            }
            EditExit::Folder { path, toggle } => {
                if let Some(position) = self.state.sidebar_rows.iter().position(
                    |row| matches!(row, SidebarRow::Folder { path: folder, .. } if *folder == path),
                ) {
                    if toggle {
                        self.toggle_folder_at(position, cx);
                    } else {
                        self.state.sidebar_cursor = position;
                    }
                    self.focus_sidebar(window, cx);
                }
            }
            EditExit::Search { range, text } => {
                self.apply_search(range, &text, cx);
                self.state.search_focus.focus(window, cx);
            }
            EditExit::Create => self.open_create_entry(window, cx),
            EditExit::Refresh => self.refresh(cx),
            EditExit::CardStatus => self.show_card_status(window, cx),
            EditExit::OpenStore => self.open_store(window, cx),
            EditExit::SwitchStore { path, preview } => {
                self.apply_open_store_selection(path, preview, cx);
            }
        }
    }

    fn focus_sidebar(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.keyboard[FocusTarget::Sidebar].focus(window, cx);
        self.state
            .list_scroll
            .scroll_to_item(self.state.sidebar_cursor, ScrollStrategy::Center);
    }

    pub(crate) fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
            return;
        }
        if self.state.entry_edit.dirty {
            let entry = &self.state.entries[index];
            if self.state.session.selected() != Some(entry) {
                self.defer_edit_exit(EditExit::Choose(entry.clone()), cx);
            }
            return;
        }
        if let Some(position) = self.state.sidebar_rows.iter().position(
            |row| matches!(row, SidebarRow::Entry { index: row_index, .. } if *row_index == index),
        ) {
            self.state.sidebar_cursor = position;
        }
        self.select_entry(index, cx);
    }

    fn select_entry(&mut self, index: usize, cx: &mut Context<Self>) {
        self.clear_qr();
        self.clear_edit();
        self.state
            .session
            .select(self.state.entries.get(index).cloned());
        self.state.reveal = None;
        self.state.copy_pending = None;
        self.clear_message();
        cx.notify();
    }

    pub(crate) fn navigate(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.state.sidebar_rows.is_empty() {
            return;
        }
        let position = self
            .state
            .sidebar_cursor
            .min(self.state.sidebar_rows.len().saturating_sub(1));
        let next = (position as isize + delta).clamp(0, self.state.sidebar_rows.len() as isize - 1)
            as usize;
        if self.state.entry_edit.dirty {
            if next != position {
                match &self.state.sidebar_rows[next] {
                    SidebarRow::Entry { index, .. } => self.choose(*index, cx),
                    SidebarRow::Folder { path, .. } => {
                        self.defer_edit_exit(
                            EditExit::Folder {
                                path: path.clone(),
                                toggle: false,
                            },
                            cx,
                        );
                    }
                }
            }
            return;
        }
        self.state.sidebar_cursor = next;
        if let SidebarRow::Entry { index, .. } = self.state.sidebar_rows[next] {
            if self.state.saving.is_none() {
                self.select_entry(index, cx);
            }
        } else {
            cx.notify();
        }
        self.state
            .list_scroll
            .scroll_to_item(next, ScrollStrategy::Center);
    }

    pub(crate) fn show_card_status(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.saving.is_some() || self.defer_edit_exit(EditExit::CardStatus, cx) {
            return;
        }
        self.clear_qr();
        if self.active_screen() == Screen::Entries {
            self.hide(cx);
            self.state.keyboard.remember(window, cx);
        }
        self.state.navigation.go_to(Page::CardDetails);
        self.state.focus.focus(window, cx);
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
            && self.state.saving.is_none()
    }

    pub(crate) fn can_refresh_shortcut(&self) -> bool {
        matches!(self.active_screen(), Screen::Entries | Screen::CardStatus)
            && self.state.saving.is_none()
            && self.state.load.is_none()
    }

    pub(crate) fn can_focus_search(&self) -> bool {
        self.state.saving.is_none()
            && matches!(
                self.active_screen(),
                Screen::Entries | Screen::CardStatus | Screen::Composer
            )
    }

    pub(crate) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_focus_search() {
            return;
        }
        if self.state.navigation.composer_open() {
            self.close_composer(cx);
        }
        if self.state.navigation.page() == Page::CardDetails {
            self.leave_card_status(cx);
        }
        if self.state.navigation.page() == Page::Entries {
            self.state.search_focus.focus(window, cx);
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
            Screen::Composer | Screen::Entries if let Some(save) = &self.state.saving => {
                // Keep polling: cancellation can race with publication on disk.
                save.worker.cancellation.cancel();
                self.set_message(i18n::text("cancelling-write"));
            }
            Screen::Composer => return self.close_composer(cx),
            Screen::CardStatus => return self.leave_card_status(cx),
            Screen::Entries if self.state.entry_edit.editing => {
                if !self.defer_edit_exit(EditExit::Hide, cx) {
                    self.cancel_edit(cx);
                }
                return;
            }
            Screen::Entries | Screen::Onboarding => {
                self.clear_qr();
                self.clear_edit();
                self.state.session.hide();
                self.state.copy_pending = None;
                self.state.reveal = None;
                self.clear_message();
            }
        }
        cx.notify();
    }
}
