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
        let target = (!input_path.is_empty())
            .then(|| move_operations::destination_entry(input_path).ok())
            .flatten();
        let invalid_target = !input_path.is_empty() && target.is_none();
        let target_exists = target
            .as_ref()
            .is_some_and(|target| self.state.entries.contains(target));
        let moving = dialog.pending.is_some();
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
                    .child(self.state.theme.panel_title(i18n::text("move-entry-title")))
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
                    .child(self.move_path_card(
                        i18n::text("move-entry-from"),
                        dialog.source.name().to_owned(),
                    ))
                    .child(
                        div()
                            .text_size(px(20.))
                            .text_color(rgb(self.state.theme.colors.accent))
                            .child("→"),
                    )
                    .child(self.move_path_card(
                        i18n::text("move-entry-to"),
                        target.as_ref().map_or_else(
                            || {
                                if input_path.is_empty() {
                                    i18n::text("move-entry-choose-path")
                                } else {
                                    input_path.to_owned()
                                }
                            },
                            |entry| entry.name().to_owned(),
                        ),
                    )),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(i18n::text("move-entry-policy-help")),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(i18n::text("move-entry-path-help")),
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
            .child(
                self.state
                    .theme
                    .label(i18n::text("move-entry-existing-folders")),
            )
            .child(
                div()
                    .id("move-folder-list")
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
                                    .filter_map(|index| dialog.folders.get(index))
                                    .map(|folder| app.move_folder_row(folder, cx))
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .track_scroll(dialog.scroll.clone())
                        .size_full(),
                    ),
            );
        if moving {
            if let Some(pending) = dialog.pending.as_ref() {
                let status = pending.progress.snapshot();
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(self.state.theme.label(i18n::text(status.title)))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(rgb(self.state.theme.colors.muted))
                                .child(i18n::text(status.detail)),
                        ),
                );
            }
        } else if target
            .as_ref()
            .is_some_and(|entry| entry.relative_file() == dialog.source.relative_file())
        {
            panel = panel.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(i18n::text("move-entry-same-path")),
            );
        } else if invalid_target {
            panel = panel.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(self.state.theme.colors.danger))
                    .child(i18n::text("move-entry-invalid-path")),
            );
        } else if target_exists {
            panel = panel.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(self.state.theme.colors.danger))
                    .child(i18n::text("move-entry-destination-exists")),
            );
        }

        let mut actions = div()
            .flex()
            .justify_end()
            .gap(px(10.))
            .debug_selector(|| "move-entry-actions".to_owned());
        if !moving
            && target.is_some()
            && !target_exists
            && target.as_ref().is_some_and(|entry| entry != &dialog.source)
        {
            actions = actions.child(
                self.state
                    .theme
                    .button("confirm-move-entry", i18n::text("move-entry-confirm"), true)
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
                    app.state.focus.focus(window);
                })),
        );
        panel = panel.child(actions);

        div()
            .id("move-entry-dialog")
            .debug_selector(|| "move-entry-dialog".to_owned())
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .cursor(CursorStyle::Arrow)
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(self.state.theme.colors.background))
            .child(panel)
            .into_any_element()
    }

    fn move_path_card(&self, label: String, path: String) -> gpui::AnyElement {
        div()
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

    fn move_folder_row(&self, path: &str, cx: &mut Context<Self>) -> gpui::AnyElement {
        let folder = path.to_owned();
        let selected = self
            .state
            .move_dialog
            .as_ref()
            .and_then(|dialog| dialog.selected_folder.as_deref())
            == Some(path);
        let depth = if path.is_empty() {
            0
        } else {
            path.matches('/').count() + 1
        };
        let label = if path.is_empty() {
            i18n::text("root-folder")
        } else {
            path.rsplit('/').next().unwrap_or(path).to_owned()
        };
        let selector = if path.is_empty() {
            "root".to_owned()
        } else {
            path.replace('/', "-")
        };
        let id = path
            .bytes()
            .fold(14_695_981_039_346_656_037_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(1_099_511_628_211_u64)
            });
        div()
            .id(("move-folder", id))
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
            .on_click(cx.listener(move |app, _, _, cx| app.select_move_folder(folder.clone(), cx)))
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
                    .child(path.to_owned()),
            )
            .into_any_element()
    }
}
