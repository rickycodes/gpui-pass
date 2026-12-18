use super::*;

impl PassApp {
    pub(super) fn lock_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.state.theme;
        let lock = &self.state.lock;
        let unavailable = !self.state.demo && !matches!(lock.policy, Some(Ok(_)));
        let (message, color) = match &lock.state {
            _ if unavailable => (i18n::text("unlock-unavailable"), theme.colors.danger),
            LockState::Failed(error) => (i18n::core_error(error), theme.colors.danger),
            LockState::Checking(_) => (
                i18n::text("status-follow-prompt-to-unlock"),
                theme.colors.muted,
            ),
            _ if self.state.demo => (i18n::text("unlock-demo"), theme.colors.muted),
            _ => (i18n::text("unlock-help"), theme.colors.muted),
        };
        let content =
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(16.))
                .max_w(px(420.))
                .child(theme.page_title(i18n::text("store-locked")))
                .child(div().text_center().text_color(rgb(color)).child(message))
                .when(!unavailable, |view| {
                    let label = if lock.checking() { "cancel" } else { "unlock" };
                    view.child(theme.button("unlock", i18n::text(label), true).on_click(
                        cx.listener(|app, _, _, cx| {
                            if app.state.lock.checking() {
                                app.cancel_unlock(cx);
                            } else {
                                app.unlock(cx);
                            }
                        }),
                    ))
                });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(self.titlebar("locked-titlebar", None, cx))
            .child(centered_screen("lock-screen").child(content))
            .into_any_element()
    }
}
