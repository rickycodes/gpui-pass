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
        let (title, help, confirm) = match dialog.kind {
            EntryTransfer::Move => (
                "move-entry-title",
                "move-entry-policy-help",
                "move-entry-confirm",
            ),
            EntryTransfer::Duplicate => (
                "duplicate-entry-title",
                "duplicate-entry-policy-help",
                "duplicate-entry-title",
            ),
        };
        let title = i18n::label(title);
        let help = i18n::label(help);
        let mut panel = self
            .state
            .theme
            .panel()
            .w(px(720.))
            .max_w(px(720.))
            .h(px(620.))
            .p(px(space::XXL))
            .flex()
            .flex_col()
            .gap(px(self.state.theme.spacing.section_gap))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.state.theme.panel_title(title.clone()))
                    .child(
                        self.state
                            .theme
                            .status_badge(i18n::label("move-entry-policy-aware")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::MD))
                    .child(self.move_path_card("move-entry-from", dialog.source.name().into()))
                    .child(
                        div()
                            .text_size(self.state.theme.font_size(20.))
                            .text_color(rgb(self.state.theme.colors.accent))
                            .child("→"),
                    )
                    .child(self.move_path_card(
                        "move-entry-to",
                        if let Some(pending) = &dialog.pending {
                            pending.destination.name().into()
                        } else if input_path.is_empty() {
                            i18n::label("move-entry-choose-path")
                        } else {
                            input_path.into()
                        },
                    )),
            )
            .child(self.state.theme.help_text(help.clone()));
        if let Some(pending) = &dialog.pending {
            let status = pending.worker.progress.snapshot();
            let detail = i18n::label(status.detail);
            panel = panel.child(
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
            panel = panel
                .child(
                    self.state
                        .theme
                        .help_text(i18n::label("move-entry-path-help")),
                )
                .child(
                    self.state
                        .theme
                        .label(i18n::label("move-entry-destination-path")),
                )
                .child(
                    div()
                        .w_full()
                        .debug_selector(|| "move-entry-path-field".to_owned())
                        .child(self.custom_entry_name_field(window, cx)),
                )
                .child(self.state.theme.label(folders.clone()))
                .child(self.move_folder_list(dialog, folders, cx));
            if let Some(Err(reason)) = destination {
                let colors = &self.state.theme.colors;
                let error = reason != "move-entry-same-path";
                panel = panel.child(
                    status_text("move-entry-path-status", i18n::label(reason), error)
                        .text_size(self.state.theme.font_size(12.))
                        .text_color(rgb(if error { colors.danger } else { colors.muted })),
                );
            }
        }

        let mut actions = div()
            .flex()
            .justify_end()
            .gap(px(space::SM))
            .debug_selector(|| "move-entry-actions".to_owned());
        if matches!(destination, Some(Ok(_))) {
            actions = actions.child(
                self.state
                    .theme
                    .button("confirm-move-entry", i18n::label(confirm), true)
                    .debug_selector(|| "confirm-move-entry".to_owned())
                    .on_click(cx.listener(|app, _, window, cx| app.confirm_move_entry(window, cx))),
            );
        }
        actions = actions.child(
            self.state
                .theme
                .button(
                    "cancel-move-entry",
                    i18n::label(
                        if dialog
                            .pending
                            .as_ref()
                            .is_some_and(|pending| pending.worker.cancellation.is_cancelled())
                        {
                            "cancelling-write"
                        } else if moving {
                            "cancel-operation"
                        } else {
                            "cancel"
                        },
                    ),
                    false,
                )
                .debug_selector(|| "cancel-move-entry".to_owned())
                .on_click(cx.listener(|app, _, _, cx| app.hide(cx))),
        );
        panel = panel.child(actions);

        centered_screen("move-entry-dialog")
            .role(gpui::Role::Dialog)
            .aria_label(title)
            .aria_description(help)
            .child(panel)
            .into_any_element()
    }

    fn move_path_card(&self, key: &'static str, path: SharedString) -> gpui::AnyElement {
        let label = i18n::label(key);
        div()
            .id(key)
            .role(gpui::Role::Group)
            .aria_label(label.clone())
            .aria_description(path.clone())
            .flex_1()
            .min_w_0()
            .p(px(space::MD))
            .border_1()
            .border_color(rgb(self.state.theme.colors.border))
            .rounded(px(self.state.theme.radii.panel))
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .child(self.state.theme.label(label))
            .child(
                div()
                    .font_family(self.state.theme.mono_font.clone())
                    .text_size(self.state.theme.font_size(12.))
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(path),
            )
            .into_any_element()
    }
}
