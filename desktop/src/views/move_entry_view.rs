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
        let title = SharedString::from(i18n::text(title));
        let help = SharedString::from(i18n::text(help));
        let mut panel = self
            .state
            .theme
            .panel()
            .w(px(720.))
            .max_w(px(720.))
            .h(px(620.))
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.state.theme.panel_title(title.clone()))
                    .child(
                        self.state
                            .theme
                            .status_badge(i18n::text("move-entry-policy-aware")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(self.move_path_card("move-entry-from", dialog.source.name().to_owned()))
                    .child(
                        div()
                            .text_size(px(20.))
                            .text_color(rgb(self.state.theme.colors.accent))
                            .child("→"),
                    )
                    .child(self.move_path_card(
                        "move-entry-to",
                        if let Some(pending) = &dialog.pending {
                            pending.destination.name().to_owned()
                        } else if input_path.is_empty() {
                            i18n::text("move-entry-choose-path")
                        } else {
                            input_path.to_owned()
                        },
                    )),
            )
            .child(self.state.theme.help_text(help.clone()));
        if let Some(pending) = &dialog.pending {
            let status = pending.worker.progress.snapshot();
            let detail = SharedString::from(i18n::text(status.detail));
            panel = panel.child(
                announcement("transfer-progress", detail.clone(), false)
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(self.state.theme.label(i18n::text(status.title)))
                    .child(self.state.theme.help_text(detail)),
            );
        } else {
            let folders = SharedString::from(i18n::text("move-entry-existing-folders"));
            panel = panel
                .child(
                    self.state
                        .theme
                        .help_text(i18n::text("move-entry-path-help")),
                )
                .child(
                    self.state
                        .theme
                        .label(i18n::text("move-entry-destination-path")),
                )
                .child(
                    div()
                        .w_full()
                        .debug_selector(|| "move-entry-path-field".to_owned())
                        .child(self.custom_entry_name_field(window, cx)),
                )
                .child(self.state.theme.label(folders.clone()))
                .child(
                    div()
                        .id("move-folder-list")
                        .role(gpui::Role::ListBox)
                        .aria_label(folders)
                        .track_focus(&self.state.keyboard[FocusTarget::Folders])
                        .focus_visible(|style| self.state.theme.list_focus(style))
                        .debug_selector(|| "move-folder-list".to_owned())
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .border_1()
                        .border_color(rgb(self.state.theme.colors.border))
                        .rounded(px(self.state.theme.radii.panel))
                        .child(
                            uniform_list(
                                "move-folders",
                                dialog.folders.len(),
                                cx.processor(|app, range: Range<usize>, _, cx| {
                                    let Some(dialog) = app.state.move_dialog.as_ref() else {
                                        return Vec::new();
                                    };
                                    range
                                        .map(|index| {
                                            app.move_folder_row(
                                                &dialog.folders[index],
                                                index,
                                                dialog.folders.len(),
                                                cx,
                                            )
                                        })
                                        .collect::<Vec<_>>()
                                }),
                            )
                            .track_scroll(&dialog.scroll)
                            .size_full(),
                        ),
                );
            if let Some(Err(reason)) = destination {
                let colors = &self.state.theme.colors;
                let error = reason != "move-entry-same-path";
                panel = panel.child(
                    status_text("move-entry-path-status", i18n::text(reason), error)
                        .text_size(px(12.))
                        .text_color(rgb(if error { colors.danger } else { colors.muted })),
                );
            }
        }

        let mut actions = div()
            .flex()
            .justify_end()
            .gap(px(10.))
            .debug_selector(|| "move-entry-actions".to_owned());
        if matches!(destination, Some(Ok(_))) {
            actions = actions.child(
                self.state
                    .theme
                    .button("confirm-move-entry", i18n::text(confirm), true)
                    .debug_selector(|| "confirm-move-entry".to_owned())
                    .on_click(cx.listener(|app, _, window, cx| app.confirm_move_entry(window, cx))),
            );
        }
        actions = actions.child(
            self.state
                .theme
                .button(
                    "cancel-move-entry",
                    i18n::text(if moving {
                        "move-entry-cancel-operation"
                    } else {
                        "cancel"
                    }),
                    false,
                )
                .debug_selector(|| "cancel-move-entry".to_owned())
                .on_click(cx.listener(|app, _, window, cx| {
                    app.cancel_move_entry(cx);
                    app.state.focus.focus(window, cx);
                })),
        );
        panel = panel.child(actions);

        centered_screen("move-entry-dialog")
            .role(gpui::Role::Dialog)
            .aria_label(title)
            .aria_description(help)
            .child(panel)
            .into_any_element()
    }

    fn move_path_card(&self, key: &'static str, path: String) -> gpui::AnyElement {
        let label = SharedString::from(i18n::text(key));
        let path = SharedString::from(path);
        div()
            .id(key)
            .role(gpui::Role::Group)
            .aria_label(label.clone())
            .aria_description(path.clone())
            .flex_1()
            .min_w_0()
            .p(px(14.))
            .border_1()
            .border_color(rgb(self.state.theme.colors.border))
            .rounded(px(self.state.theme.radii.panel))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(self.state.theme.label(label))
            .child(
                div()
                    .font_family(self.state.theme.mono_font)
                    .text_size(px(12.))
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(path),
            )
            .into_any_element()
    }

    fn move_folder_row(
        &self,
        path: &str,
        index: usize,
        count: usize,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let input = self.state.custom_entry_name.trim();
        let selected =
            !input.is_empty() && input.rsplit_once('/').map_or("", |(folder, _)| folder) == path;
        let depth = if path.is_empty() {
            0
        } else {
            path.matches('/').count() + 1
        };
        let label = SharedString::from(if path.is_empty() {
            i18n::text("root-folder")
        } else {
            path.rsplit('/').next().unwrap_or(path).to_owned()
        });
        let full_path = SharedString::from(path.to_owned());
        let folder = full_path.clone();
        let selector = if path.is_empty() {
            "root".to_owned()
        } else {
            path.replace('/', "-")
        };
        div()
            .id(("move-folder", index))
            .role(gpui::Role::ListBoxOption)
            .aria_label(if path.is_empty() {
                label.clone()
            } else {
                full_path.clone()
            })
            .aria_position_in_set(index)
            .aria_size_of_set(count)
            .aria_selected(selected)
            .when(selected, |row| row.aria_active_descendant())
            .debug_selector(move || format!("move-folder-{selector}"))
            .w_full()
            .h(px(42.))
            .px(px(14.))
            .pl(px(14. + depth as f32 * 18.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(rgb(if selected {
                self.state.theme.colors.accent_surface
            } else {
                self.state.theme.colors.background
            }))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(self.state.theme.colors.hover)))
            .on_click(cx.listener(move |app, _, window, cx| {
                app.state.keyboard[FocusTarget::Folders].focus(window, cx);
                app.select_move_folder(folder.to_string(), cx);
            }))
            .child(
                div()
                    .w(px(16.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(if selected { "✓" } else { "›" }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .child(label),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(full_path),
            )
            .into_any_element()
    }
}
