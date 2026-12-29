use super::*;
use gpui::{LineCap, PathBuilder, PathStyle, StrokeOptions, point};

fn folder_checkmark(color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let style = StrokeOptions {
                line_width: 1.5,
                line_cap: LineCap::Round,
                ..Default::default()
            };
            let mut path =
                PathBuilder::stroke(px(style.line_width)).with_style(PathStyle::Stroke(style));
            let center = bounds.center();
            path.move_to(center + point(px(-5.), px(0.)));
            path.line_to(center + point(px(-2.), px(3.)));
            path.line_to(center + point(px(5.), px(-4.)));
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .size(px(16.))
}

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
        let depth = if path.is_empty() {
            0
        } else {
            path.matches('/').count() + 1
        };
        let full_path = SharedString::from(path);
        let label = if path.is_empty() {
            i18n::label("root-folder")
        } else if let Some((_, name)) = path.rsplit_once('/') {
            name.into()
        } else {
            full_path.clone()
        };
        let folder = full_path.clone();
        let selector = full_path.clone();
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
            .debug_selector(move || {
                if selector.is_empty() {
                    "move-folder-root".to_owned()
                } else {
                    format!("move-folder-{}", selector.replace('/', "-"))
                }
            })
            .w_full()
            .h(px(42.))
            .pr(px(space::LG))
            .pl(px(space::LG + depth as f32 * space::LG))
            .flex()
            .items_center()
            .gap(px(space::SM))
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
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .text_color(rgb(self.state.theme.colors.muted))
                    .when(selected, |icon| {
                        icon.child(folder_checkmark(self.state.theme.colors.muted))
                    })
                    .when(!selected, |icon| icon.child("›")),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .typography(&self.state.theme, Type::BODY)
                    .child(label),
            )
            .child(
                div()
                    .typography(&self.state.theme, Type::CAPTION)
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(full_path),
            )
            .into_any_element()
    }
}
