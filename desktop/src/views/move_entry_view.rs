use super::*;

impl PassApp {
    pub(super) fn move_entry_view(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some(dialog) = self.state.move_dialog.as_ref() else {
            return div().into_any_element();
        };
        let input_path = self.state.custom_entry_name.trim();
        let moving = dialog.pending.is_some();
        let destination = (!moving && !input_path.is_empty())
            .then(|| dialog.destination(input_path, &self.state.entries));
        let (title, help) = match dialog.kind {
            EntryTransfer::Move => ("move-entry-title", "move-entry-policy-help"),
            EntryTransfer::Duplicate => ("duplicate-entry-title", "duplicate-entry-policy-help"),
        };
        let title = i18n::label(title);
        let help = i18n::label(help);
        let theme = &self.state.theme;
        let mut panel = theme
            .form_panel(720.)
            .h(px(theme::FORM_HEIGHT))
            .child(theme.panel_title(title.clone()))
            .child(self.transfer_path("move-entry-from", dialog.source.name()));
        if let Some(pending) = &dialog.pending {
            let status = pending.worker.progress.snapshot();
            let detail = i18n::label(status.detail);
            panel = panel
                .child(self.transfer_path("move-entry-to", pending.destination.name()))
                .child(
                    announcement("transfer-progress", detail.clone(), false)
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(space::XS))
                        .child(self.state.theme.label(i18n::label(status.title)))
                        .child(self.state.theme.help_text(detail)),
                );
        } else {
            let folders = i18n::label("move-entry-existing-folders");
            let feedback = match destination {
                Some(Err("move-entry-same-path")) => theme
                    .help_text(i18n::label("move-entry-same-path"))
                    .into_any_element(),
                Some(Err(reason)) => {
                    status_text("move-entry-path-status", i18n::label(reason), true)
                        .typography(theme, Type::SECONDARY)
                        .text_color(rgb(theme.colors.danger))
                        .into_any_element()
                }
                _ => theme
                    .help_text(i18n::label("move-entry-path-help"))
                    .into_any_element(),
            };
            panel = panel
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::SM))
                        .child(theme.label(i18n::label("move-entry-destination-path")))
                        .child(
                            div()
                                .w_full()
                                .debug_selector(|| "move-entry-path-field".to_owned())
                                .child(self.custom_entry_name_field(window, cx)),
                        )
                        .child(div().min_h(px(Type::SECONDARY.line_height)).child(feedback)),
                )
                .child(theme.label(folders.clone()))
                .child(self.move_folder_list(dialog, folders, cx));
        }

        let confirm = title.clone();
        let confirm = if matches!(destination, Some(Ok(_))) {
            theme
                .button("confirm-move-entry", confirm, ButtonStyle::Primary)
                .on_click(cx.listener(|app, _, window, cx| app.confirm_move_entry(window, cx)))
        } else {
            theme.disabled_button("confirm-move-entry", confirm)
        };
        let cancel = match &dialog.pending {
            Some(pending) if pending.worker.cancellation.is_cancelled() => "cancelling-write",
            Some(_) => "cancel-operation",
            None => "cancel",
        };
        panel = panel.child(theme.help_text(help.clone())).child(
            theme
                .action_row()
                .debug_selector(|| "move-entry-actions".to_owned())
                .child(
                    theme
                        .button(
                            "cancel-move-entry",
                            i18n::label(cancel),
                            ButtonStyle::Secondary,
                        )
                        .debug_selector(|| "cancel-move-entry".to_owned())
                        .on_click(cx.listener(|app, _, _, cx| app.hide(cx))),
                )
                .child(confirm.debug_selector(|| "confirm-move-entry".to_owned())),
        );

        centered_screen("move-entry-dialog")
            .role(gpui::Role::Dialog)
            .aria_label(title)
            .aria_description(help)
            .child(panel)
            .into_any_element()
    }

    fn transfer_path(&self, key: &'static str, path: &str) -> gpui::Stateful<Div> {
        let theme = &self.state.theme;
        let label = i18n::label(key);
        let path = SharedString::from(path);
        div()
            .id(key)
            .role(gpui::Role::Group)
            .aria_label(label.clone())
            .aria_description(path.clone())
            .flex()
            .items_center()
            .gap(px(space::SM))
            .child(theme.label(label).flex_shrink_0())
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .typography(theme, Type::METADATA)
                    .child(path),
            )
    }
}
