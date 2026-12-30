use super::*;

impl PassApp {
    pub(super) fn lock_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.state.theme;
        let lock = &self.state.lock;
        let unavailable = !self.state.demo && !matches!(lock.policy, Some(Ok(_)));
        let (message, color) = match &lock.state {
            _ if unavailable => (i18n::label("unlock-unavailable"), theme.colors.danger),
            LockState::Failed(error) => (i18n::core_error(error).into(), theme.colors.danger),
            LockState::Checking(_) => (
                i18n::label("status-follow-prompt-to-unlock"),
                theme.colors.muted,
            ),
            _ if self.state.demo => (i18n::label("unlock-demo"), theme.colors.muted),
            _ => (i18n::label("unlock-help"), theme.colors.muted),
        };
        let title = i18n::label("store-locked");
        let content = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(theme.spacing.section_gap))
            .max_w(px(420.))
            .child(theme.page_title(title.clone()))
            .child(
                status_text(
                    "lock-status",
                    message,
                    unavailable || matches!(lock.state, LockState::Failed(_)),
                )
                .w_full()
                .min_h(px(2. * Type::BODY.line_height))
                .flex()
                .flex_col()
                .justify_center()
                .text_center()
                .text_color(rgb(color)),
            )
            .when(!unavailable, |view| {
                let label = if lock.checking() { "cancel" } else { "unlock" };
                view.child(
                    theme
                        .button("unlock", i18n::label(label), ButtonStyle::Primary)
                        .min_w(px(120.))
                        .flex_shrink_0()
                        .on_click(cx.listener(|app, _, _, cx| {
                            if app.state.lock.checking() {
                                app.cancel_unlock(cx);
                            } else {
                                app.unlock(cx);
                            }
                        })),
                )
            });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(self.titlebar("locked-titlebar", None, cx))
            .child(
                centered_screen("lock-screen")
                    .role(gpui::Role::Dialog)
                    .aria_label(title)
                    .child(content),
            )
            .into_any_element()
    }
}
