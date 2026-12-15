use super::*;

impl PassApp {
    pub(super) fn confirmation_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.state.theme;
        let help = div().text_size(px(13.)).text_color(rgb(theme.colors.muted));
        let (screen_id, entry, title, warning, confirm) = match &self.state.pending_confirmation {
            Some(PendingConfirmation::Delete(entry)) => (
                "delete-confirmation",
                entry,
                theme.label(i18n::text("remove-password-entry")),
                help.line_height(px(21.))
                    .child(i18n::text("delete-entry-history-warning")),
                theme
                    .destructive_button("confirm-delete", i18n::text("delete-entry"))
                    .on_click(cx.listener(|app, _, _, cx| app.confirm_delete(cx))),
            ),
            Some(PendingConfirmation::Overwrite(pending)) => (
                "overwrite-confirmation",
                &pending.entry,
                div()
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(i18n::text("overwrite-entry-title")),
                help.line_height(px(18.))
                    .child(i18n::text("overwrite-entry-help")),
                theme
                    .danger_button("confirm-overwrite", i18n::text("overwrite-entry-confirm"))
                    .on_click(cx.listener(|app, _, _, cx| app.confirm_overwrite(cx))),
            ),
            None => return div().into_any_element(),
        };
        app_view::centered_screen(screen_id)
            .child(
                theme
                    .panel()
                    .w(px(520.))
                    .max_w(px(520.))
                    .p(px(32.))
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(title)
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(entry.name().to_owned()),
                    )
                    .child(warning)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(
                                theme
                                    .button("cancel-confirmation", i18n::text("cancel"), false)
                                    .on_click(cx.listener(|app, _, _, cx| app.hide(cx))),
                            )
                            .child(confirm),
                    ),
            )
            .into_any_element()
    }
}
