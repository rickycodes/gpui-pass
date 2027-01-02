use super::*;
use gpui::{Animation, AnimationExt, relative};
use std::time::Duration;

impl PassApp {
    fn sidebar_row_frame(
        &self,
        id: impl Into<gpui::ElementId>,
        depth: usize,
        highlight: Option<u32>,
    ) -> gpui::Stateful<Div> {
        let colors = &self.state.theme.colors;
        self.state
            .theme
            .list_row(
                id,
                highlight.map(|color| gpui::Hsla::from(rgb(color)).opacity(0.65)),
            )
            .aria_level(depth + 1)
            .h(px(56.))
            .pr(px(space::XL))
            .pl(px(space::XL + depth as f32 * space::LG))
            .overflow_hidden()
            .border_b_1()
            .border_color(colors.divider())
    }

    fn entry_row(&self, index: usize, depth: usize, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let entry = &self.state.entries[index];
        let active = self.state.session.selected() == Some(entry);
        let matches = entry.match_ranges(&self.state.search_terms);
        let colors = &self.state.theme.colors;
        self.sidebar_row_frame(
            ("entry", index),
            depth,
            active.then_some(colors.accent_surface),
        )
        .aria_selected(active)
        .flex_col()
        .justify_center()
        .gap(px(space::XS))
        .when(active, |row| {
            row.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(space::XXS))
                    .bg(rgb(colors.accent))
                    .with_animation(
                        "selection-bar",
                        Animation::new(Duration::from_millis(220)).with_easing(|t| t * (2. - t)),
                        |bar, progress| bar.h(relative(progress)),
                    ),
            )
        })
        .on_click(cx.listener(move |app, _, window, cx| {
            app.state.keyboard[FocusTarget::Sidebar].focus(window, cx);
            app.choose(index, cx);
        }))
        .child(
            div()
                .w_full()
                .truncate()
                .typography(&self.state.theme, Type::EMPHASIS)
                .child(self.search_label(
                    entry.title(),
                    entry.name().len() - entry.title().len(),
                    &matches,
                )),
        )
        .when(
            !self.state.search_terms.is_empty() && !entry.folder().is_empty(),
            |row| {
                row.child(
                    div()
                        .w_full()
                        .truncate()
                        .typography(&self.state.theme, Type::CAPTION)
                        .text_color(rgb(colors.muted))
                        .child(self.search_label(entry.folder(), 0, &matches)),
                )
            },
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
        self.sidebar_row_frame(
            folder_path.clone(),
            depth,
            focused.then_some(self.state.theme.colors.nav_highlight),
        )
        .aria_label(folder_path.clone())
        .aria_expanded(expanded)
        .items_center()
        .gap(px(space::SM))
        .on_click(cx.listener(move |app, _, window, cx| {
            app.state.keyboard[FocusTarget::Sidebar].focus(window, cx);
            app.toggle_folder(&folder_path, cx);
        }))
        .child(icon(
            if expanded {
                icons::EXPANDED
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
                .typography(&self.state.theme, Type::EMPHASIS)
                .child(self.search_label(label, path.len() - label.len(), &matches)),
        )
        .child(
            div()
                .typography(&self.state.theme, Type::COUNTER)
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
            .debug_selector(move || format!("sidebar-row-{position}"))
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
        let section = || div().flex().flex_col().p(px(space::XL)).gap(px(space::SM));
        div()
            .w(px(302.))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(self.state.theme.colors.divider())
            .bg(rgb(self.state.theme.colors.background))
            .child(
                section()
                    .border_b_1()
                    .border_color(self.state.theme.colors.divider())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(self.state.theme.label(entries.clone()))
                            .child(
                                div()
                                    .typography(&self.state.theme, Type::COUNTER)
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
                                .typography(&self.state.theme, Type::BODY)
                                .text_color(rgb(self.state.theme.colors.muted))
                                .child(message),
                        )
                    }),
            )
            .child(
                section()
                    .border_t_1()
                    .border_color(self.state.theme.colors.divider())
                    .child(self.state.theme.label(if self.state.demo {
                        i18n::label("demo-store")
                    } else {
                        i18n::label("current-store")
                    }))
                    .child(
                        div()
                            .typography(&self.state.theme, Type::METADATA)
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
                            .typography(&self.state.theme, Type::SECONDARY)
                            .text_color(rgb(self.state.theme.colors.accent))
                            .hover(|style| style.underline())
                            .on_click(cx.listener(|app, _, window, cx| app.open_store(window, cx)))
                            .flex()
                            .items_center()
                            .gap(px(space::XS))
                            .child(open_store)
                            .child(icon(icons::EXTERNAL, self.state.theme.colors.accent)),
                    ),
            )
            .into_any_element()
    }
}
