use super::*;

fn footer_shortcut(
    theme: &Theme,
    selector: &'static str,
    keys: impl IntoElement,
    label: SharedString,
) -> Div {
    theme
        .shortcut(keys, label)
        .debug_selector(move || selector.to_owned())
}

impl PassApp {
    pub(super) fn footer(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let bar = if let Some(notification) = &self.state.notification {
            notification_bar(
                &self.state.theme,
                notification.message.clone(),
                notification.kind,
                cx,
            )
        } else if let Some(status) = self.state.operation_status() {
            let title = i18n::label(status.title);
            let detail = i18n::label(status.detail);
            let mut args = FluentArgs::new();
            args.set("title", title.as_str());
            args.set("detail", detail.as_str());
            notification_bar(
                &self.state.theme,
                i18n::text_with_args("operation-summary", &args),
                NotificationKind::Info,
                cx,
            )
        } else if self.state.device_verification.running()
            || self.state.verification_notification_until.is_some()
        {
            let state = self.state.device_verification.state();
            let kind = match state {
                VerificationState::Verified => NotificationKind::Success,
                VerificationState::Untrusted
                | VerificationState::TimedOut
                | VerificationState::Failed => NotificationKind::Error,
                _ => NotificationKind::Info,
            };
            notification_bar(&self.state.theme, state.message(), kind, cx)
        } else if let Some(seconds) = self
            .state
            .clipboard
            .remaining_seconds(cx.background_executor().now())
        {
            let entry_name = self
                .state
                .clipboard
                .source()
                .map(Cow::Borrowed)
                .unwrap_or_else(|| Cow::Owned(i18n::text("generic-entry")));
            footer_bar(&self.state.theme)
                .gap(px(space::LG))
                .bg(rgb(self.state.theme.colors.surface))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_1()
                        .min_w_0()
                        .gap(px(space::SM))
                        .text_color(rgb(self.state.theme.colors.ink))
                        .child({
                            let mut args = FluentArgs::new();
                            args.set("entry", entry_name.as_ref());
                            status_text(
                                "copied-entry",
                                i18n::text_with_args("copied-entry", &args),
                                false,
                            )
                            .min_w_0()
                            .truncate()
                        })
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_color(rgb(self.state.theme.colors.muted))
                                .child({
                                    let mut args = FluentArgs::new();
                                    args.set("seconds", seconds.min(i64::MAX as u64) as i64);
                                    layout_text(
                                        cx,
                                        i18n::text_with_args("clipboard-restores-in", &args),
                                    )
                                }),
                        ),
                )
                .child(
                    self.state
                        .theme
                        .button(
                            "restore-clipboard-now",
                            i18n::label("restore-now"),
                            ButtonStyle::Secondary,
                        )
                        .debug_selector(|| "restore-clipboard-now".to_owned())
                        .flex_shrink_0()
                        .py_0()
                        .h(px(self
                            .state
                            .theme
                            .spacing
                            .chrome_height
                            .min(theme::chrome::CONTROL)))
                        .on_click(cx.listener(|app, _, _, cx| app.restore_pass_clipboard(cx))),
                )
        } else {
            let screen = self.active_screen();
            let text_input_focused = self.state.custom_entry_name_focus.is_focused(window)
                || self.state.composer_content_focus.is_focused(window);
            let show_search = self.can_focus_search();
            let entry_actions_available = screen == Screen::Entries && !text_input_focused;
            let selected_entry = self.state.session.selected().is_some();
            let entry_revealed = selected_entry && self.visible_entry(Instant::now()).is_some();
            let show_browse = entry_actions_available && !self.state.sidebar_rows.is_empty();
            let show_reveal = entry_actions_available && selected_entry && !entry_revealed;
            let show_copy = entry_actions_available && selected_entry;
            let show_refresh = self.can_refresh_shortcut();
            let show_new_entry = self.can_create_entry_shortcut();
            let show_hide =
                screen == Screen::Entries && entry_revealed && self.state.saving.is_none();
            let show_cancel = matches!(
                screen,
                Screen::CardStatus | Screen::Composer | Screen::QrCode
            ) || (screen == Screen::Entries && self.state.saving.is_some());
            let available =
                window.viewport_size().width - px(2. * self.state.theme.spacing.footer_horizontal);
            footer_bar(&self.state.theme)
                .gap(px(space::XL))
                .when(available < px(980.), |bar| {
                    bar.typography(&self.state.theme, Type::SECONDARY)
                        .gap(px(space::LG))
                })
                .overflow_hidden()
                .when(show_search, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-search",
                        i18n::label("shortcut-keys-search"),
                        i18n::label("shortcut-search"),
                    ))
                })
                .when(show_browse, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-browse",
                        div()
                            .id("browse-keys")
                            .role(gpui::Role::Group)
                            .flex()
                            .aria_label(i18n::label("shortcut-keys-browse"))
                            .child(icon(icons::UP, self.state.theme.colors.nav_muted))
                            .child(icon(icons::DOWN, self.state.theme.colors.nav_muted)),
                        i18n::label("shortcut-browse"),
                    ))
                })
                .when(show_reveal, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-reveal",
                        i18n::label("shortcut-keys-reveal"),
                        i18n::label("shortcut-reveal"),
                    ))
                })
                .when(show_copy, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-copy",
                        i18n::label("shortcut-keys-copy"),
                        i18n::label("shortcut-copy"),
                    ))
                })
                .when(show_refresh, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-refresh",
                        i18n::label("shortcut-keys-refresh"),
                        i18n::label("shortcut-refresh"),
                    ))
                })
                .when(show_new_entry, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-new-entry",
                        i18n::label("shortcut-keys-new-entry"),
                        i18n::label("shortcut-new-entry"),
                    ))
                })
                .when(show_hide, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-hide",
                        i18n::label("shortcut-keys-escape"),
                        i18n::label("shortcut-hide"),
                    ))
                })
                .when(show_cancel, |footer| {
                    footer.child(footer_shortcut(
                        &self.state.theme,
                        "footer-shortcut-cancel",
                        i18n::label("shortcut-keys-escape"),
                        i18n::label("cancel"),
                    ))
                })
        };
        bar.when(self.state.demo, |bar| {
            bar.child(self.state.theme.status_badge(i18n::label("demo")).ml_auto())
        })
    }
}

fn footer_bar(theme: &Theme) -> Div {
    div()
        .h(px(theme.spacing.chrome_height))
        .flex_shrink_0()
        .px(px(theme.spacing.footer_horizontal))
        .flex()
        .items_center()
        .border_t_1()
        .border_color(theme.colors.divider())
}

fn notification_bar(
    theme: &Theme,
    message: impl Into<SharedString>,
    kind: NotificationKind,
    cx: &mut App,
) -> Div {
    let message = message.into();
    let colors = &theme.colors;
    let (background, border, text) = match kind {
        NotificationKind::Info => (colors.background, colors.border, colors.ink),
        NotificationKind::Success => (colors.accent_surface, colors.accent, colors.ink),
        NotificationKind::Error => (colors.danger_surface, colors.danger_border, colors.danger),
    };
    footer_bar(theme)
        .debug_selector(|| "footer-status".to_owned())
        .border_color(rgb(border))
        .bg(rgb(background))
        .child(
            announcement(
                "notification",
                message.clone(),
                kind == NotificationKind::Error,
            )
            .child(layout_text(cx, message))
            .flex_1()
            .min_w_0()
            .text_color(rgb(text)),
        )
}
