use super::*;

impl PassApp {
    pub(super) fn confirmation_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.state.theme;
        let (screen_id, entry, title, warning, confirm) = match &self.state.pending_confirmation {
            Some(PendingConfirmation::Delete(entry)) => (
                "delete-confirmation",
                entry,
                "remove-password-entry",
                "delete-entry-history-warning",
                theme
                    .destructive_button("confirm-delete", i18n::text("delete-entry"))
                    .on_click(cx.listener(|app, _, _, cx| app.confirm_delete(cx))),
            ),
            Some(PendingConfirmation::Overwrite(pending)) => (
                "overwrite-confirmation",
                &pending.entry,
                "overwrite-entry-title",
                "overwrite-entry-help",
                theme
                    .danger_button("confirm-overwrite", i18n::text("overwrite-entry-confirm"))
                    .on_click(cx.listener(|app, _, _, cx| app.confirm_overwrite(cx))),
            ),
            None => return div().into_any_element(),
        };
        let deleting = matches!(
            self.state.pending_confirmation,
            Some(PendingConfirmation::Delete(_))
        );
        let title = SharedString::from(i18n::text(title));
        let warning = SharedString::from(i18n::text(warning));
        centered_screen(screen_id)
            .role(gpui::Role::AlertDialog)
            .aria_label(format!("{title} {}", entry.name()))
            .aria_description(warning.clone())
            .child(
                theme
                    .panel()
                    .w(px(520.))
                    .max_w(px(520.))
                    .p(px(32.))
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(if deleting {
                        theme.label(title)
                    } else {
                        div()
                            .text_size(px(18.))
                            .line_height(px(24.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(title)
                    })
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(entry.name().to_owned()),
                    )
                    .child(
                        status_text("confirmation-warning", warning, true)
                            .text_size(px(13.))
                            .text_color(rgb(theme.colors.muted))
                            .line_height(px(if deleting { 21. } else { 18. })),
                    )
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
