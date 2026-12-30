use super::*;

impl PassApp {
    pub(super) fn move_folder_list(
        &self,
        dialog: &MoveDialogState,
        folders: SharedString,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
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
            .bg(rgb(self.state.theme.colors.background))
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
            )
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
        let full_path = SharedString::from(path);
        let label = if path.is_empty() {
            i18n::label("root-folder")
        } else {
            full_path.clone()
        };
        let folder = full_path.clone();
        let selector = full_path;
        div()
            .id(("move-folder", index))
            .role(gpui::Role::ListBoxOption)
            .aria_label(label.clone())
            .aria_position_in_set(index)
            .aria_size_of_set(count)
            .aria_selected(selected)
            .when(selected, |row| row.aria_active_descendant())
            .debug_selector(move || {
                if selector.is_empty() {
                    "move-folder-root".to_owned()
                } else {
                    format!("move-folder-{}", selector.replace('/', "-"))
                }
            })
            .w_full()
            .h(px(42.))
            .px(px(space::LG))
            .flex()
            .items_center()
            .gap(px(space::SM))
            .cursor_pointer()
            .when(selected, |row| {
                row.bg(rgb(self.state.theme.colors.accent_surface))
            })
            .when(!selected, |row| {
                row.hover(|style| style.bg(rgb(self.state.theme.colors.hover)))
            })
            .active(|style| style.bg(rgb(self.state.theme.colors.accent_surface)))
            .on_click(cx.listener(move |app, _, window, cx| {
                app.state.keyboard[FocusTarget::Folders].focus(window, cx);
                app.select_move_folder(folder.to_string(), cx);
            }))
            .child(icon(
                if selected {
                    icons::CHECK
                } else {
                    icons::COLLAPSED
                },
                self.state.theme.colors.muted,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .typography(&self.state.theme, Type::BODY)
                    .child(label),
            )
            .into_any_element()
    }
}
