use super::*;

const MAX_PREVIEW_BYTES: usize = 16 * 1024;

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
        let revealed = self.state.session.revealed(Instant::now());
        let editing = self.state.entry_edit.editing;
        let preview = revealed
            .filter(|_| !editing)
            .map(|secret| split_preview(secret.expose()));
        let body = div()
            .id("detail-scroll")
            .role(gpui::Role::Region)
            .when(window.is_a11y_active(), |detail| {
                detail.aria_label(entry.name().to_owned())
            })
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(self.state.theme.spacing.content_horizontal))
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(self.password_status(revealed.is_some()))
            .child(self.password_panel(preview.map(|(text, _)| text), window, cx))
            .when(editing && self.state.entry_edit.conflict, |body| {
                body.child(self.edit_conflict_panel(cx))
            })
            .child(self.entry_actions(revealed.is_some(), cx))
            .when(
                preview.is_some_and(|(_, omitted)| !omitted.is_empty()),
                |body| {
                    body.child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(self.state.theme.colors.muted))
                            .child(i18n::text("long-content-truncated")),
                    )
                },
            );
        detail
            .child(self.entry_header(entry))
            .child(body)
            .into_any_element()
    }

    fn entry_header(&self, entry: &Entry) -> Div {
        let theme = &self.state.theme;
        let folder = if entry.folder().is_empty() {
            i18n::text("root-folder")
        } else {
            entry.folder().to_owned()
        };
        div()
            .px(px(theme.spacing.content_horizontal))
            .pt(px(theme.spacing.content_vertical))
            .pb(px(28.))
            .border_b_1()
            .border_color(rgb(theme.colors.border))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(theme.label(folder))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(theme.spacing.section_gap))
                    .child(
                        theme
                            .page_title(entry.title().to_owned())
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(theme.status_badge(i18n::text("encrypted-on-disk"))),
            )
            .child(
                div()
                    .font_family(theme.mono_font)
                    .text_size(px(11.))
                    .text_color(rgb(theme.colors.muted))
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(entry.name().to_owned()),
            )
    }

    fn password_status(&self, revealed: bool) -> Div {
        let theme = &self.state.theme;
        // Announce visibility changes, not every tick of the countdown.
        let status: SharedString = if revealed {
            let mut args = FluentArgs::new();
            args.set("seconds", format!("{:02}", self.state.seconds));
            i18n::text_with_args("entry-hides-in", &args)
        } else if self.state.session.is_pending() {
            i18n::text("entry-unlocking")
        } else {
            i18n::text("entry-hidden")
        }
        .into();
        let label = if revealed {
            i18n::text("entry-visible").into()
        } else {
            status.clone()
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(theme.label(i18n::text("password")))
            .child(
                announcement("password-status", label, false)
                    .font_family(theme.mono_font)
                    .text_size(px(10.))
                    .text_color(rgb(if revealed {
                        theme.colors.accent
                    } else {
                        theme.colors.muted
                    }))
                    .child(status),
            )
    }

    fn password_panel(
        &self,
        preview: Option<&str>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let password = self
            .state
            .theme
            .panel()
            .bg(rgb(self.state.theme.colors.background))
            .w_full()
            .min_w_0()
            .min_h(px(96.));
        if self.state.entry_edit.editing {
            password.child(self.composer_content_field(window, cx))
        } else if let Some(text) = preview {
            password.flex_shrink_0().child(
                self.state
                    .theme
                    .secret_text("password-text")
                    .child(text.to_owned()),
            )
        } else {
            password.child(
                div().flex().items_center().justify_between().child(
                    div()
                        .text_size(px(24.))
                        .text_color(rgb(self.state.theme.colors.placeholder))
                        .child("••••••••••••"),
                ),
            )
        }
    }

    fn empty_detail(&self, cx: &mut Context<Self>) -> Div {
        if self.store_is_loading() {
            return div().flex_1().flex().items_center().justify_center().child(
                announcement("store-loading", i18n::text("loading-store"), false)
                    .child(loading_spinner(self.state.theme.colors.accent)),
            );
        }
        let has_query = !self.state.query.is_empty();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .justify_center()
            .px(px(60.))
            .gap(px(18.))
            .child(self.brand_mark(56., self.state.theme.colors.accent))
            .child(
                status_text(
                    "empty-results",
                    i18n::text(if has_query {
                        "no-search-results"
                    } else {
                        "empty-store-title"
                    }),
                    false,
                )
                .text_size(px(30.)),
            )
            .child(
                div()
                    .max_w(px(380.))
                    .text_size(px(14.))
                    .line_height(px(24.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(if has_query {
                        i18n::text("no-search-results-help")
                    } else {
                        i18n::text("empty-store-help")
                    }),
            )
            .when(
                !has_query && self.state.store.is_some() && !self.state.demo,
                |view| {
                    view.child(
                        self.state
                            .theme
                            .button("empty-new-entry", i18n::text("new-entry"), true)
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
