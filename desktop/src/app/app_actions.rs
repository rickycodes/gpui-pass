use super::*;
use gpui::Div;

actions!(
    pass,
    [
        Hide,
        Lock,
        Unlock,
        OpenCreateEntry,
        InsertNewline,
        Reveal,
        Refresh,
        FocusSearch,
        NextEntry,
        PreviousEntry,
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        Copy,
        CopyEntry,
        Cut,
        Paste,
        Start,
        End,
        SelectAll,
        FocusNext,
        FocusPrevious,
        ActivateRow,
        ToggleFullscreen,
        Quit
    ]
);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Hide, Some("Pass")),
        KeyBinding::new("ctrl-l", Lock, Some("Pass")),
        KeyBinding::new("enter", Unlock, Some("Locked")),
        KeyBinding::new("enter", Reveal, Some("Entries")),
        KeyBinding::new("space", ActivateRow, Some("Sidebar")),
        KeyBinding::new("ctrl-n", OpenCreateEntry, Some("Pass")),
        KeyBinding::new("shift-enter", InsertNewline, Some("Pass")),
        KeyBinding::new("ctrl-r", Refresh, Some("Pass")),
        KeyBinding::new("ctrl-f", FocusSearch, Some("Pass")),
        KeyBinding::new("down", NextEntry, Some("Pass")),
        KeyBinding::new("up", PreviousEntry, Some("Pass")),
        KeyBinding::new("backspace", Backspace, Some("Pass")),
        KeyBinding::new("delete", Delete, Some("Pass")),
        KeyBinding::new("left", Left, Some("Pass")),
        KeyBinding::new("right", Right, Some("Pass")),
        KeyBinding::new("shift-left", SelectLeft, Some("Pass")),
        KeyBinding::new("shift-right", SelectRight, Some("Pass")),
        KeyBinding::new("shift-up", SelectUp, Some("Pass")),
        KeyBinding::new("shift-down", SelectDown, Some("Pass")),
        KeyBinding::new("ctrl-c", Copy, Some("Pass")),
        KeyBinding::new("ctrl-shift-c", CopyEntry, Some("Entries")),
        KeyBinding::new("ctrl-x", Cut, Some("Pass")),
        KeyBinding::new("ctrl-v", Paste, Some("Pass")),
        KeyBinding::new("home", Start, Some("Pass")),
        KeyBinding::new("end", End, Some("Pass")),
        KeyBinding::new("ctrl-a", SelectAll, Some("Pass")),
        KeyBinding::new("tab", FocusNext, Some("Pass")),
        KeyBinding::new("shift-tab", FocusPrevious, Some("Pass")),
        KeyBinding::new("ctrl-q", Quit, Some("Pass")),
        KeyBinding::new("f11", ToggleFullscreen, Some("Pass")),
    ]);
}

impl PassApp {
    pub(super) fn bind_actions(view: Div, locked: bool, cx: &mut Context<Self>) -> Div {
        let view = view
            .on_action(cx.listener(|_, _: &FocusNext, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, window, cx| window.focus_prev(cx)))
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .on_action(
                cx.listener(|_, _: &ToggleFullscreen, window, _| window.toggle_fullscreen()),
            );
        if locked {
            return view
                .on_action(cx.listener(|app, _: &Hide, _, cx| app.cancel_unlock(cx)))
                .on_action(cx.listener(|app, _: &Lock, _, cx| app.cancel_unlock(cx)))
                .on_action(cx.listener(|app, _: &Unlock, window, cx| {
                    if app.state.focus.is_focused(window) {
                        app.unlock(cx);
                    } else {
                        cx.propagate();
                    }
                }));
        }
        let view = view.on_action(cx.listener(|app, _: &Lock, _, cx| app.lock(cx)));
        view.on_action(cx.listener(|app, _: &Hide, window, cx| {
            let composer_was_open = app.state.navigation.composer_open();
            let move_dialog_was_open = app.state.move_dialog.is_some();
            app.hide(cx);
            if (composer_was_open && !app.state.navigation.composer_open())
                || (move_dialog_was_open && app.state.move_dialog.is_none())
            {
                app.state.focus.focus(window, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &OpenCreateEntry, window, cx| {
            if app.can_create_entry_shortcut() {
                app.open_create_entry(window, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &InsertNewline, window, cx| {
            if app.text_editor_active() && app.state.composer_content_focus.is_focused(window) {
                app.replace_composer_content(None, "\n", cx);
            }
        }))
        .on_action(cx.listener(|app, _: &Reveal, window, cx| {
            if app.browsing(window) {
                app.activate_row(window, cx);
            } else {
                cx.propagate();
            }
        }))
        .on_action(cx.listener(|app, _: &ActivateRow, window, cx| {
            app.activate_row(window, cx);
        }))
        .on_action(cx.listener(|app, _: &Refresh, _, cx| {
            if app.can_refresh_shortcut() {
                app.refresh(cx);
            }
        }))
        .on_action(cx.listener(|app, _: &FocusSearch, window, cx| {
            if matches!(
                app.active_screen(),
                Screen::Entries | Screen::CardStatus | Screen::Composer
            ) {
                app.focus_search(window, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &NextEntry, window, cx| {
            app.vertical_key(1, window, cx);
        }))
        .on_action(cx.listener(|app, _: &PreviousEntry, window, cx| {
            app.vertical_key(-1, window, cx);
        }))
        .on_action(cx.listener(|app, _: &Backspace, window, cx| {
            if !app.state.qr.is_open() {
                app.backspace(window, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &Delete, window, cx| {
            if !app.state.qr.is_open() {
                app.delete(window, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &Left, window, cx| {
            app.horizontal_key(-1, window, cx);
        }))
        .on_action(cx.listener(|app, _: &Right, window, cx| {
            app.horizontal_key(1, window, cx);
        }))
        .on_action(cx.listener(|app, _: &SelectLeft, window, cx| {
            if app.state.custom_entry_name_focus.is_focused(window) {
                app.select_custom_entry_name(-1, cx);
            } else if app.text_editor_active()
                && app.state.composer_content_focus.is_focused(window)
            {
                app.select_edit_text(-1, false, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &SelectRight, window, cx| {
            if app.state.custom_entry_name_focus.is_focused(window) {
                app.select_custom_entry_name(1, cx);
            } else if app.text_editor_active()
                && app.state.composer_content_focus.is_focused(window)
            {
                app.select_edit_text(1, false, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &SelectUp, window, cx| {
            if app.text_editor_active() && app.state.composer_content_focus.is_focused(window) {
                app.select_edit_text(-1, true, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &SelectDown, window, cx| {
            if app.text_editor_active() && app.state.composer_content_focus.is_focused(window) {
                app.select_edit_text(1, true, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &Copy, window, cx| app.copy_edit_selection(window, cx)))
        .on_action(cx.listener(|app, _: &CopyEntry, window, cx| {
            if app.entries_shortcuts_available()
                && !app.state.entry_edit.editing
                && !app.state.composer_content_focus.is_focused(window)
                && !app.state.custom_entry_name_focus.is_focused(window)
            {
                app.copy_selected(cx);
            }
        }))
        .on_action(cx.listener(|app, _: &Cut, window, cx| app.cut_edit_selection(window, cx)))
        .on_action(cx.listener(|app, _: &Paste, window, cx| app.paste_edit_text(window, cx)))
        .on_action(cx.listener(|app, _: &Start, window, cx| app.move_edge(false, window, cx)))
        .on_action(cx.listener(|app, _: &End, window, cx| app.move_edge(true, window, cx)))
        .on_action(cx.listener(|app, _: &SelectAll, window, cx| {
            if app.state.custom_entry_name_focus.is_focused(window) {
                let len = app.state.custom_entry_name.len();
                app.state.custom_entry_name_input.select_all(len);
                cx.notify();
            } else if app.state.composer_content_focus.is_focused(window) {
                let len = app.state.composer_content.len();
                app.state.composer_input.select_all(len);
                cx.notify();
            } else if app.entries_shortcuts_available() && app.state.search_focus.is_focused(window)
            {
                app.state.selection = 0..app.state.query.len();
                cx.notify();
            }
        }))
    }

    pub(super) fn browsing(&self, window: &Window) -> bool {
        self.entries_shortcuts_available()
            && (self.state.search_focus.is_focused(window)
                || self.state.keyboard[FocusTarget::Sidebar].is_focused(window)
                || self.state.focus.is_focused(window))
    }

    pub(super) fn vertical_key(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.composer_content_focus.is_focused(window) && self.text_editor_active() {
            self.move_vertical(delta, window, cx);
        } else if self.browsing(window) {
            self.navigate(delta, cx);
        } else if self.state.keyboard[FocusTarget::Folders].is_focused(window)
            && let Some(dialog) = &self.state.move_dialog
        {
            let path = self
                .state
                .custom_entry_name
                .trim()
                .rsplit_once('/')
                .map_or("", |(path, _)| path);
            let current = dialog
                .folders
                .iter()
                .position(|folder| folder == path)
                .unwrap_or(0);
            let index = current
                .saturating_add_signed(delta)
                .min(dialog.folders.len().saturating_sub(1));
            if let Some(folder) = dialog.folders.get(index) {
                dialog.scroll.scroll_to_item(index, ScrollStrategy::Center);
                self.select_move_folder(folder.clone(), cx);
            }
        }
    }

    pub(super) fn horizontal_key(&mut self, delta: isize, window: &Window, cx: &mut Context<Self>) {
        if self.state.keyboard[FocusTarget::Strength].is_focused(window) {
            self.state.generation_words = self
                .state
                .generation_words
                .saturating_add_signed(delta)
                .clamp(MIN_MEMORABLE_WORDS, MAX_MEMORABLE_WORDS);
            cx.notify();
        } else if (self.browsing(window)
            || self.state.custom_entry_name_focus.is_focused(window)
            || self.state.composer_content_focus.is_focused(window))
            && !self.move_sidebar_horizontally(delta, window, cx)
        {
            self.move_cursor(delta, window, cx);
        }
    }
    pub(super) fn activate_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.keyboard[FocusTarget::Sidebar].is_focused(window)
            && let Some(SidebarRow::Folder { path, .. }) =
                self.state.sidebar_rows.get(self.state.sidebar_cursor)
        {
            self.toggle_folder(&path.clone(), cx);
        } else {
            self.reveal(window, cx);
        }
    }
}
