use super::*;

impl PassApp {
    fn entry_row(&self, index: usize, depth: usize, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let entry = &self.state.entries[index];
        let active = self.state.session.selected() == Some(entry);
        let matches = entry.match_ranges(&self.state.search_terms);
        div()
            .id(("entry", index))
            .aria_level(depth + 1)
            .aria_selected(active)
            .w_full()
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .pr(px(space::XL))
            .pl(px(space::XL + depth as f32 * space::LG))
            .py(px(space::LG))
            .h(px(76.))
            .overflow_hidden()
            .border_b_1()
            .border_color(rgb(self.state.theme.colors.border))
            .border_l_2()
            .border_color(rgb(if active {
                self.state.theme.colors.accent
            } else {
                self.state.theme.colors.border
            }))
            .bg(rgb(if active {
                self.state.theme.colors.accent_surface
            } else {
                self.state.theme.colors.background
            }))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(self.state.theme.colors.hover)))
            .on_click(cx.listener(move |app, _, window, cx| {
                app.state.keyboard[FocusTarget::Sidebar].focus(window, cx);
                app.choose(index, cx);
            }))
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(self.state.theme.font_size(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(self.search_label(
                        entry.title(),
                        entry.name().len() - entry.title().len(),
                        &matches,
                    )),
            )
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(self.state.theme.font_size(11.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(if entry.folder().is_empty() {
                        gpui::StyledText::new(i18n::label("root-folder"))
                    } else {
                        self.search_label(entry.folder(), 0, &matches)
                    }),
            )
    }

    fn folder_row(
        &self,
        path: &str,
        depth: usize,
        first_entry: &Entry,
        count: usize,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let expanded = self.state.folder_expanded(path);
        let folder_path = SharedString::from(path);
        let label = path.rsplit('/').next().unwrap_or(path);
        let matches = first_entry.match_ranges(&self.state.search_terms);
        div()
            .id(folder_path.clone())
            .aria_label(folder_path.clone())
            .aria_level(depth + 1)
            .aria_expanded(expanded)
            .w_full()
            .h(px(76.))
            .pr(px(space::XL))
            .pl(px(space::XL + depth as f32 * space::LG))
            .flex()
            .items_center()
            .gap(px(space::SM))
            .border_b_1()
            .border_color(rgb(self.state.theme.colors.border))
            .bg(rgb(if focused {
                self.state.theme.colors.nav_highlight
            } else {
                self.state.theme.colors.background
            }))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(self.state.theme.colors.hover)))
            .on_click(cx.listener(move |app, _, window, cx| {
                app.state.keyboard[FocusTarget::Sidebar].focus(window, cx);
                app.toggle_folder(&folder_path, cx);
            }))
            .child(
                div()
                    .w(px(16.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(if expanded { "⌄" } else { "›" }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(self.state.theme.font_size(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(self.search_label(label, path.len() - label.len(), &matches)),
            )
            .child(
                div()
                    .font_family(self.state.theme.mono_font.clone())
                    .text_size(self.state.theme.font_size(11.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(format!("{count:02}")),
            )
    }

    fn sidebar_row(
        &self,
        position: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let focused = position == self.state.sidebar_cursor;
        let row = match &self.state.sidebar_rows[position] {
            SidebarRow::Folder {
                path,
                first_entry,
                depth,
                count,
            } => self
                .folder_row(
                    path,
                    *depth,
                    &self.state.entries[*first_entry],
                    *count,
                    focused,
                    cx,
                )
                .when(window.is_a11y_active(), |row| {
                    // AccessKit's Linux adapter does not export the expanded state yet.
                    row.aria_description(i18n::label(if self.state.folder_expanded(path) {
                        "folder-expanded"
                    } else {
                        "folder-collapsed"
                    }))
                }),
            SidebarRow::Entry { index, depth } => self
                .entry_row(*index, *depth, cx)
                .when(window.is_a11y_active(), |row| {
                    row.aria_label(self.state.entries[*index].name())
                }),
        };
        row.role(gpui::Role::TreeItem)
            .when(focused, |row| row.aria_active_descendant())
            .into_any_element()
    }

    fn entry_list(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let list = uniform_list(
            "entries",
            self.state.sidebar_rows.len(),
            cx.processor(|app, range: Range<usize>, window, cx| {
                range
                    .map(|i| app.sidebar_row(i, window, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.state.list_scroll)
        .size_full();
        let handle = self.state.list_scroll.0.borrow();
        crate::scroll::damped_scroll(
            list,
            handle.base_handle.clone(),
            handle.deferred_scroll_to_item.is_some(),
            window,
            cx,
        )
    }

    pub(super) fn sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let entries = i18n::label("your-entries");
        let open_store = i18n::label("open-another-store");
        let section = || {
            div()
                .flex()
                .flex_col()
                .px(px(space::XL))
                .py(px(space::SM))
                .gap(px(space::XS))
        };
        div()
            .w(px(302.))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(rgb(self.state.theme.colors.border))
            .bg(rgb(self.state.theme.colors.background))
            .child(
                section()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(self.state.theme.label(entries.clone()))
                            .child(
                                div()
                                    .font_family(self.state.theme.mono_font.clone())
                                    .text_size(self.state.theme.font_size(11.))
                                    .text_color(rgb(self.state.theme.colors.muted))
                                    .child(format!("{:02}", self.state.filtered.len())),
                            ),
                    )
                    .child(self.search_field(window, cx)),
            )
            .child(
                div()
                    .id("entry-list")
                    .role(gpui::Role::Tree)
                    .aria_label(entries)
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .when(!self.state.sidebar_rows.is_empty(), |view| {
                        view.track_focus(&self.state.keyboard[FocusTarget::Sidebar])
                            .key_context("Sidebar")
                            .focus_visible(|style| self.state.theme.list_focus(style))
                            .child(self.entry_list(window, cx))
                    })
                    .when(self.state.filtered.is_empty(), |view| {
                        let message = i18n::label(if self.state.load.is_some() {
                            "reading-entry-names"
                        } else if self.state.query.is_empty() {
                            "no-entries-to-show"
                        } else {
                            "no-matching-entries"
                        });
                        view.child(
                            div()
                                .id("entry-list-status")
                                .role(gpui::Role::Status)
                                .aria_label(message.clone())
                                .p(px(space::XL))
                                .text_size(self.state.theme.font_size(13.))
                                .text_color(rgb(self.state.theme.colors.muted))
                                .child(message),
                        )
                    }),
            )
            .child(
                section()
                    .border_t_1()
                    .border_color(rgb(self.state.theme.colors.border))
                    .child(self.state.theme.label(if self.state.demo {
                        i18n::label("demo-store")
                    } else {
                        i18n::label("current-store")
                    }))
                    .child(
                        div()
                            .text_size(self.state.theme.font_size(11.))
                            .font_family(self.state.theme.mono_font.clone())
                            .text_color(rgb(self.state.theme.colors.muted))
                            .overflow_hidden()
                            .child(self.path_label()),
                    )
                    .child(
                        self.state
                            .theme
                            .control("open-store")
                            .role(gpui::Role::Button)
                            .aria_label(open_store.clone())
                            .text_size(self.state.theme.font_size(12.))
                            .text_color(rgb(self.state.theme.colors.accent))
                            .cursor_pointer()
                            .on_click(cx.listener(|app, _, window, cx| app.open_store(window, cx)))
                            .child(open_store),
                    ),
            )
            .into_any_element()
    }
}
