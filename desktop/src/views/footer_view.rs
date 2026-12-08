use super::*;

fn footer_shortcut(
    theme: &Theme,
    selector: &'static str,
    keys: &'static str,
    label: String,
) -> Div {
    theme
        .shortcut(keys, label)
        .debug_selector(move || selector.to_owned())
}

impl PassApp {
    pub(super) fn footer(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        if let Some(notification) = &self.state.notification {
            notification_bar(
                &self.state.theme,
                notification.message.clone(),
                notification.kind == NotificationKind::Error,
            )
        } else if let Some(status) = self.state.operation_status() {
            notification_bar(
                &self.state.theme,
                format!(
                    "{} · {}",
                    i18n::text(status.title),
                    i18n::text(status.detail)
                ),
                false,
            )
        } else if self.state.device_verification.running()
            || self.state.verification_notification_until.is_some()
        {
            notification_bar(
                &self.state.theme,
                self.state.device_verification.state().message(),
                false,
            )
        } else if let Some(seconds) = self.state.clipboard.remaining_seconds(Instant::now()) {
            let entry_name = self
                .state
                .clipboard
                .source()
                .map(str::to_owned)
                .unwrap_or_else(|| i18n::text("generic-entry"));
            div()
                .h(px(self.state.theme.spacing.chrome_height))
                .flex_shrink_0()
                .px(px(self.state.theme.spacing.footer_horizontal))
                .flex()
                .items_center()
                .justify_between()
                .border_t_1()
                .border_color(rgb(self.state.theme.colors.border))
                .bg(rgb(self.state.theme.colors.surface))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(11.))
                        .text_color(rgb(self.state.theme.colors.ink))
                        .child({
                            let mut args = FluentArgs::new();
                            args.set("entry", entry_name.as_str());
                            i18n::text_with_args("copied-entry", &args)
                        })
                        .child(div().text_color(rgb(self.state.theme.colors.muted)).child({
                            let mut args = FluentArgs::new();
                            args.set("seconds", seconds.min(i64::MAX as u64) as i64);
                            i18n::text_with_args("clipboard-restores-in", &args)
                        })),
                )
                .child(
                    self.state
                        .theme
                        .button("restore-clipboard-now", i18n::text("restore-now"), false)
                        .h(px(28.))
                        .on_click(cx.listener(|app, _, _, cx| app.restore_pass_clipboard(cx))),
                )
        } else {
            let shortcut_view = self.shortcut_view();
            let text_input_focused = self.state.custom_entry_name_focus.is_focused(window)
                || self.state.composer_content_focus.is_focused(window);
            let show_search = matches!(
                shortcut_view,
                ShortcutView::Entries | ShortcutView::CardStatus | ShortcutView::Composer
            );
            let entry_actions_available = shortcut_view == ShortcutView::Entries
                && !text_input_focused
                && !self.state.entry_edit.editing;
            let selected_entry = self.state.session.selected().is_some();
            let entry_revealed =
                selected_entry && self.state.session.revealed(Instant::now()).is_some();
            let show_browse = entry_actions_available && !self.state.sidebar_rows.is_empty();
            let show_reveal = entry_actions_available && selected_entry && !entry_revealed;
            let show_copy = entry_actions_available && selected_entry;
            let show_refresh = self.can_refresh_shortcut();
            let show_new_entry = self.can_create_entry_shortcut();
            let show_hide = entry_actions_available && entry_revealed;
            let show_cancel = matches!(
                shortcut_view,
                ShortcutView::CardStatus | ShortcutView::Composer | ShortcutView::Confirmation
            ) || (shortcut_view == ShortcutView::Entries
                && self.state.entry_edit.editing);
            div()
                .h(px(self.state.theme.spacing.chrome_height))
                .flex_shrink_0()
                .px(px(self.state.theme.spacing.footer_horizontal))
                .flex()
                .items_center()
                .border_t_1()
                .border_color(rgb(self.state.theme.colors.border))
                .gap(px(18.))
                .overflow_hidden()
                .when(show_search, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-search",
                        "Ctrl F",
                        i18n::text("shortcut-search"),
                    ))
                })
                .when(show_browse, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-browse",
                        "↑ ↓",
                        i18n::text("shortcut-browse"),
                    ))
                })
                .when(show_reveal, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-reveal",
                        "Enter",
                        i18n::text("shortcut-reveal"),
                    ))
                })
                .when(show_copy, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-copy",
                        "Ctrl Shift C",
                        i18n::text("shortcut-copy"),
                    ))
                })
                .when(show_refresh, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-refresh",
                        "Ctrl R",
                        i18n::text("shortcut-refresh"),
                    ))
                })
                .when(show_new_entry, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-new-entry",
                        "Ctrl N",
                        i18n::text("shortcut-new-entry"),
                    ))
                })
                .when(show_hide, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-hide",
                        "Esc",
                        i18n::text("shortcut-hide"),
                    ))
                })
                .when(show_cancel, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-cancel",
                        "Esc",
                        i18n::text("cancel"),
                    ))
                })
        }
    }
}

pub(super) fn notification_bar(
    theme: &Theme,
    message: impl Into<SharedString>,
    is_error: bool,
) -> Div {
    let background = if is_error {
        theme.colors.danger_surface
    } else {
        theme.colors.accent_surface
    };
    let border = if is_error {
        theme.colors.danger_border
    } else {
        theme.colors.border
    };
    let text = if is_error {
        theme.colors.danger
    } else {
        theme.colors.ink
    };
    div()
        .debug_selector(|| "footer-status".to_owned())
        .h(px(theme.spacing.chrome_height))
        .flex_shrink_0()
        .px(px(theme.spacing.footer_horizontal))
        .flex()
        .items_center()
        .border_t_1()
        .border_color(rgb(border))
        .bg(rgb(background))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(rgb(text))
                .child(message.into()),
        )
}
