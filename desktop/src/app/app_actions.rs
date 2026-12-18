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
        SwitchFocus,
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
        KeyBinding::new("tab", SwitchFocus, Some("Entries")),
        KeyBinding::new("shift-tab", SwitchFocus, Some("Entries")),
        KeyBinding::new("ctrl-q", Quit, Some("Pass")),
        KeyBinding::new("f11", ToggleFullscreen, Some("Pass")),
    ]);
}

impl PassApp {
    pub(super) fn bind_actions(view: Div, locked: bool, cx: &mut Context<Self>) -> Div {
        let view = view
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .on_action(
                cx.listener(|_, _: &ToggleFullscreen, window, _| window.toggle_fullscreen()),
            );
        if locked {
            return view
                .on_action(cx.listener(|app, _: &Hide, _, cx| app.cancel_unlock(cx)))
                .on_action(cx.listener(|app, _: &Lock, _, cx| app.cancel_unlock(cx)))
                .on_action(cx.listener(|app, _: &Unlock, _, cx| app.unlock(cx)));
        }
        let view = view.on_action(cx.listener(|app, _: &Lock, _, cx| app.lock(cx)));
        view.on_action(cx.listener(|app, _: &Hide, window, cx| {
            let composer_was_open = app.state.navigation.composer_open();
            let move_dialog_was_open = app.state.move_dialog.is_some();
            app.hide(cx);
            if (composer_was_open && !app.state.navigation.composer_open())
                || (move_dialog_was_open && app.state.move_dialog.is_none())
            {
                app.state.focus.focus(window);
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
            if app.entries_shortcuts_available()
                && !app.state.composer_content_focus.is_focused(window)
                && !app.state.custom_entry_name_focus.is_focused(window)
            {
                app.reveal(window, cx);
            }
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
            if app.state.custom_entry_name_focus.is_focused(window) {
            } else if app.state.composer_content_focus.is_focused(window)
                && app.text_editor_active()
            {
                app.move_vertical(1, window, cx);
            } else if app.entries_shortcuts_available() {
                app.navigate(1, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &PreviousEntry, window, cx| {
            if app.state.custom_entry_name_focus.is_focused(window) {
            } else if app.state.composer_content_focus.is_focused(window)
                && app.text_editor_active()
            {
                app.move_vertical(-1, window, cx);
            } else if app.entries_shortcuts_available() {
                app.navigate(-1, cx);
            }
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
            if (app.entries_shortcuts_available()
                || app.state.custom_entry_name_focus.is_focused(window)
                || app.state.composer_content_focus.is_focused(window))
                && !app.move_sidebar_horizontally(-1, window, cx)
            {
                app.move_cursor(-1, window, cx);
            }
        }))
        .on_action(cx.listener(|app, _: &Right, window, cx| {
            if (app.entries_shortcuts_available()
                || app.state.custom_entry_name_focus.is_focused(window)
                || app.state.composer_content_focus.is_focused(window))
                && !app.move_sidebar_horizontally(1, window, cx)
            {
                app.move_cursor(1, window, cx);
            }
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
        .on_action(cx.listener(|app, _: &SwitchFocus, window, cx| {
            if app.entries_shortcuts_available() {
                if app.state.search_focus.is_focused(window) {
                    app.state.focus.focus(window);
                } else {
                    app.state.search_focus.focus(window);
                }
                cx.notify();
            }
        }))
    }
}
