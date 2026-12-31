use super::*;

const MAX_PREVIEW_BYTES: usize = editor_input::MAX_EDIT_BYTES;

fn split_preview(text: &str) -> (&str, &str) {
    let mut end = text.len().min(MAX_PREVIEW_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.split_at(end)
}

impl PassApp {
    pub(super) fn details(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let detail = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(self.state.theme.colors.surface));
        let Some(entry) = self.state.session.selected() else {
            return detail.child(self.empty_detail(cx)).into_any_element();
        };
        let revealed = self.visible_entry(Instant::now());
        let editable = revealed
            .is_some_and(|text| self.state.entry_edit.editing || editor_input::supported(text));
        let preview = revealed.filter(|_| !editable).map(split_preview);
        let body = div()
            .id("detail-scroll")
            .role(gpui::Role::Region)
            .when(window.is_a11y_active(), |detail| {
                detail.aria_label(entry.name())
            })
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(self.state.theme.spacing.content_horizontal))
            .py(px(self.state.theme.spacing.content_vertical))
            .flex()
            .flex_col()
            .gap(px(space::XL))
            .child(self.password_heading(revealed.is_some(), window))
            .child(self.password_panel(editable, preview.map(|(text, _)| text), window, cx))
            .when(
                self.state.entry_edit.conflict && self.state.entry_edit.pending_exit.is_none(),
                |body| body.child(self.edit_conflict_panel(cx)),
            )
            .child(self.entry_actions(revealed.is_some(), cx))
            .when(preview.is_some(), |body| {
                body.child(
                    div()
                        .typography(&self.state.theme, Type::SECONDARY)
                        .text_color(rgb(self.state.theme.colors.muted))
                        .child(i18n::label(
                            if preview.is_some_and(|(_, omitted)| !omitted.is_empty()) {
                                "long-content-truncated"
                            } else {
                                "editor-limit"
                            },
                        )),
                )
            });
        detail
            .child(self.entry_header(entry))
            .child(body)
            .into_any_element()
    }

    fn entry_header(&self, entry: &Entry) -> Div {
        let theme = &self.state.theme;
        let folder = if entry.folder().is_empty() {
            i18n::label("root-folder")
        } else {
            entry.folder().into()
        };
        div()
            .px(px(theme.spacing.content_horizontal))
            .py(px(theme.spacing.content_vertical))
            .border_b_1()
            .border_color(theme.colors.divider())
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(theme.label(folder))
            .child(theme.page_title(entry.title()).truncate())
            .when(!entry.folder().is_empty(), |header| {
                header.child(
                    div()
                        .typography(theme, Type::METADATA)
                        .text_color(rgb(theme.colors.muted))
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(SharedString::from(entry.name())),
                )
            })
    }

    fn password_heading(&self, revealed: bool, window: &Window) -> Div {
        let theme = &self.state.theme;
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(theme.label(i18n::label("password")))
            .when(window.is_a11y_active(), |row| {
                let label = if revealed {
                    "entry-visible"
                } else if self.state.session.is_pending() {
                    "entry-unlocking"
                } else {
                    "entry-hidden"
                };
                row.child(announcement("password-status", i18n::label(label), false))
            })
            .when(revealed, |row| {
                let mut args = FluentArgs::new();
                args.set("seconds", format!("{:02}", self.state.seconds));
                row.child(
                    div()
                        .typography(theme, Type::COUNTER)
                        .text_color(rgb(theme.colors.accent))
                        .child(i18n::text_with_args("entry-hides-in", &args)),
                )
            })
    }

    fn password_panel(
        &self,
        editing: bool,
        preview: Option<&str>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = &self.state.theme;
        // Scroll long previews inside the panel so Reveal and Hide stay under the pointer.
        let preview_height = 3. * Type::PASSWORD.line_height;
        let height = preview_height + 2. * theme.spacing.panel_padding + 2.;
        let password = if editing {
            div().flex()
        } else {
            theme.panel().bg(rgb(theme.colors.background))
        }
        .w_full()
        .min_w_0()
        .h(px(height))
        .flex_shrink_0();
        if editing {
            password.child(self.composer_content_field(window, cx))
        } else if let Some(text) = preview {
            password.child(
                self.state
                    .theme
                    .secret_text("password-text")
                    .h(px(preview_height))
                    .overflow_y_scroll()
                    .child(SharedString::from(text)),
            )
        } else {
            password.child(
                div()
                    .flex()
                    .items_center()
                    .h(px(Type::PASSWORD.line_height))
                    .gap(px(space::XS))
                    .children((0..12).map(|_| {
                        div()
                            .size(px(10.))
                            .rounded_full()
                            .bg(rgb(theme.colors.placeholder))
                    })),
            )
        }
    }

    fn empty_detail(&self, cx: &mut Context<Self>) -> Div {
        if self.store_is_loading() {
            return div().flex_1().flex().items_center().justify_center().child(
                announcement("store-loading", i18n::label("loading-store"), false)
                    .child(loading_spinner(self.state.theme.colors.accent)),
            );
        }
        let has_query = !self.state.query.is_empty();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .justify_center()
            .px(px(self.state.theme.spacing.content_horizontal))
            .gap(px(self.state.theme.spacing.section_gap))
            .child(self.brand_mark(56., self.state.theme.colors.accent))
            .child(
                status_text(
                    "empty-results",
                    i18n::label(if has_query {
                        "no-search-results"
                    } else {
                        "empty-store-title"
                    }),
                    false,
                )
                .typography(&self.state.theme, Type::PAGE),
            )
            .child(
                div()
                    .max_w(px(380.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(if has_query {
                        i18n::label("no-search-results-help")
                    } else {
                        i18n::label("empty-store-help")
                    }),
            )
            .when(
                !has_query && self.state.store.is_some() && !self.state.demo,
                |view| {
                    view.child(
                        self.state
                            .theme
                            .button(
                                "empty-new-entry",
                                i18n::label("new-entry"),
                                ButtonStyle::Primary,
                            )
                            .track_focus(&self.state.keyboard[FocusTarget::EmptyCreate])
                            .w(px(208.))
                            .on_click(
                                cx.listener(|app, _, window, cx| app.open_create_entry(window, cx)),
                            ),
                    )
                },
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_keeps_text_at_the_byte_limit_and_omits_partial_characters() {
        let mut text = "é".repeat(MAX_PREVIEW_BYTES / 2 - 2);
        text.push('🦀');
        assert_eq!(split_preview(&text), (text.as_str(), ""));

        text.insert(MAX_PREVIEW_BYTES - 4, 'x');
        let (visible, omitted) = split_preview(&text);
        assert_eq!(visible, &text[..MAX_PREVIEW_BYTES - 3]);
        assert_eq!(omitted, "🦀");
    }
}
