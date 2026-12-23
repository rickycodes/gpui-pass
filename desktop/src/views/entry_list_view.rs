use super::*;
use gpui::{AnimationExt, Pixels, SpringAnimation, SpringConfig};

// Critically damped at 11 rad/s, matching the original sidebar glide.
const SCROLL_SPRING: SpringConfig = SpringConfig::new(121., 22., 1.);

impl PassApp {
    pub(super) fn entry_row(
        &self,
        index: usize,
        depth: usize,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let entry = &self.state.entries[index];
        let active = self.state.session.selected() == Some(entry);
        let matches = entry.match_ranges(&self.state.search_terms);
        div()
            .id(("entry", index))
            .w_full()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(22.))
            .pl(px(22. + depth as f32 * 16.))
            .py(px(16.))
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
                    .text_size(px(14.))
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
                    .text_size(px(11.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(if entry.folder().is_empty() {
                        gpui::StyledText::new(i18n::text("root-folder"))
                    } else {
                        self.search_label(entry.folder(), 0, &matches)
                    }),
            )
            .into_any_element()
    }

    pub(super) fn folder_row(
        &self,
        path: &str,
        depth: usize,
        first_entry: &Entry,
        count: usize,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let expanded = self.state.folder_expanded(path);
        let focused = self
            .state
            .sidebar_rows
            .get(self.state.sidebar_cursor)
            .is_some_and(
                |row| matches!(row, SidebarRow::Folder { path: row_path, .. } if row_path == path),
            );
        let folder_path = path.to_owned();
        let folder_id = folder_path
            .bytes()
            .fold(14_695_981_039_346_656_037_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(1_099_511_628_211_u64)
            });
        let label = path.rsplit('/').next().unwrap_or(path);
        let matches = first_entry.match_ranges(&self.state.search_terms);
        div()
            .id(("folder", folder_id))
            .w_full()
            .h(px(76.))
            .px(px(22.))
            .pl(px(22. + depth as f32 * 16.))
            .flex()
            .items_center()
            .gap(px(8.))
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
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(self.search_label(label, path.len() - label.len(), &matches)),
            )
            .child(
                div()
                    .font_family(self.state.theme.mono_font)
                    .text_size(px(11.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(format!("{count:02}")),
            )
            .into_any_element()
    }

    pub(super) fn sidebar_row(&self, row: &SidebarRow, cx: &mut Context<Self>) -> gpui::AnyElement {
        match row {
            SidebarRow::Folder {
                path,
                first_entry,
                depth,
                count,
            } => self.folder_row(path, *depth, &self.state.entries[*first_entry], *count, cx),
            SidebarRow::Entry { index, depth } => self.entry_row(*index, *depth, cx),
        }
    }

    fn entry_list(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let handle = self.state.list_scroll.0.borrow();
        let scroll = handle.base_handle.clone();
        let target = window.use_state(cx, |_, _| None::<(Pixels, bool)>);
        let motion = target.update(cx, |target, _| {
            // Keyboard and search jumps take precedence over an unfinished glide.
            if handle.deferred_scroll_to_item.is_some() {
                *target = None;
            } else if let Some((y, _)) = target {
                *y = (*y).max(-scroll.max_offset().y);
            }
            *target
        });
        let input = scroll.clone();
        let list = uniform_list(
            "entries",
            self.state.sidebar_rows.len(),
            cx.processor(|app, range: Range<usize>, _, cx| {
                range
                    .map(|i| app.sidebar_row(&app.state.sidebar_rows[i], cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.state.list_scroll)
        .size_full()
        // Keep the tracked offset, but don't also apply GPUI's immediate wheel delta.
        .overflow_hidden()
        .on_scroll(move |event, window, cx| {
            let delta = event.delta.pixel_delta(window.line_height()).y;
            if delta == px(0.) {
                return;
            }
            let down = delta < px(0.);
            let min = -input.max_offset().y;
            let previous = *target.read(cx);
            let start = match previous {
                Some((y, direction)) if direction == down => y.max(min),
                _ => input.offset().y,
            };
            let next = (start + delta).clamp(min, px(0.));
            if next != previous.map_or(start, |(y, _)| y) {
                target.write(cx, Some((next, down)));
            }
        });
        let Some((y, down)) = motion else {
            return list.into_any_element();
        };
        let spring = SpringAnimation::new(SCROLL_SPRING)
            .to(y)
            .from(scroll.offset().y)
            .with_epsilon(0.8);
        // A reversal starts at the visible row with no leftover velocity.
        list.with_spring(("sidebar-scroll", down as usize), spring, move |list, y| {
            scroll.set_offset(gpui::point(px(0.), y));
            list
        })
        .into_any_element()
    }

    pub(super) fn sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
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
                div()
                    .px(px(22.))
                    .pt(px(26.))
                    .pb(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.state.theme.label(i18n::text("your-entries")))
                    .child(
                        div()
                            .font_family(self.state.theme.mono_font)
                            .text_size(px(11.))
                            .text_color(rgb(self.state.theme.colors.muted))
                            .child(format!("{:02}", self.state.filtered.len())),
                    ),
            )
            .child(
                div()
                    .px(px(18.))
                    .pb(px(20.))
                    .child(self.search_field(window, cx)),
            )
            .child(
                div()
                    .id("entry-list")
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
                        view.child(
                            div()
                                .p(px(24.))
                                .text_size(px(13.))
                                .text_color(rgb(self.state.theme.colors.muted))
                                .child(if self.state.load.is_some() {
                                    i18n::text("reading-entry-names")
                                } else if self.state.query.is_empty() {
                                    i18n::text("no-entries-to-show")
                                } else {
                                    i18n::text("no-matching-entries")
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .p(px(22.))
                    .border_t_1()
                    .border_color(rgb(self.state.theme.colors.border))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(self.state.theme.label(if self.state.demo {
                        i18n::text("demo-store")
                    } else {
                        i18n::text("current-store")
                    }))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_family(self.state.theme.mono_font)
                            .text_color(rgb(self.state.theme.colors.muted))
                            .overflow_hidden()
                            .child(self.path_label()),
                    )
                    .child(
                        self.state
                            .theme
                            .control("open-store")
                            .mt(px(8.))
                            .text_size(px(12.))
                            .text_color(rgb(self.state.theme.colors.accent))
                            .cursor_pointer()
                            .on_click(cx.listener(|app, _, window, cx| app.open_store(window, cx)))
                            .child(i18n::text("open-another-store")),
                    ),
            )
            .into_any_element()
    }
}
