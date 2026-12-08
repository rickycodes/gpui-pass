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
        let entry = self.state.session.selected();
        let now = Instant::now();
        let revealed = self.state.session.revealed(now);
        let preview = revealed
            .filter(|_| !self.state.entry_edit.editing)
            .map(|secret| split_preview(secret.expose()));
        let pending = self.state.session.is_pending();
        let qr_available = entry.is_some();
        let mut detail = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(self.state.theme.colors.surface));
        if let Some(entry) = entry {
            let folder = if entry.folder().is_empty() {
                i18n::text("root-folder")
            } else {
                entry.folder().to_owned()
            };
            detail = detail.child(
                div()
                    .px(px(self.state.theme.spacing.content_horizontal))
                    .pt(px(self.state.theme.spacing.content_vertical))
                    .pb(px(28.))
                    .border_b_1()
                    .border_color(rgb(self.state.theme.colors.border))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(self.state.theme.label(folder.to_owned()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(self.state.theme.spacing.section_gap))
                            .child(
                                self.state
                                    .theme
                                    .page_title(entry.title().to_owned())
                                    .flex_1()
                                    .min_w_0()
                                    .truncate(),
                            )
                            .child(
                                self.state
                                    .theme
                                    .status_badge(i18n::text("encrypted-on-disk")),
                            ),
                    )
                    .child(
                        div()
                            .font_family(self.state.theme.mono_font)
                            .text_size(px(11.))
                            .text_color(rgb(self.state.theme.colors.muted))
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(entry.name().to_owned()),
                    ),
            );

            let mut body = div()
                .id("detail-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(self.state.theme.spacing.content_horizontal))
                .flex()
                .flex_col()
                .gap(px(24.));
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.state.theme.label(i18n::text("password")))
                    .child(
                        div()
                            .font_family(self.state.theme.mono_font)
                            .text_size(px(10.))
                            .text_color(rgb(if revealed.is_some() {
                                self.state.theme.colors.accent
                            } else {
                                self.state.theme.colors.muted
                            }))
                            .child(if revealed.is_some() {
                                let mut args = FluentArgs::new();
                                args.set("seconds", format!("{:02}", self.state.seconds));
                                i18n::text_with_args("entry-hides-in", &args)
                            } else if pending {
                                i18n::text("entry-unlocking")
                            } else {
                                i18n::text("entry-hidden")
                            }),
                    ),
            );
            let mut password = self
                .state
                .theme
                .panel()
                .bg(rgb(self.state.theme.colors.background))
                .w_full()
                .min_w_0()
                .min_h(px(96.));
            if self.state.entry_edit.editing {
                password = password.child(self.composer_content_field(window, cx));
            } else if let Some((text, _)) = preview {
                password = password.flex_shrink_0().child(
                    div()
                        .id("password-text")
                        .font_family(self.state.theme.mono_font)
                        .text_size(px(18.))
                        .line_height(px(26.))
                        .child(text.to_owned()),
                );
            } else {
                password = password.child(
                    div().flex().items_center().justify_between().child(
                        div()
                            .text_size(px(24.))
                            .text_color(rgb(self.state.theme.colors.placeholder))
                            .child("••••••••••••"),
                    ),
                );
            }
            body = body.child(password);
            if self.state.entry_edit.editing && self.state.entry_edit.conflict {
                body = body.child(
                    div()
                        .id("edit-conflict")
                        .w_full()
                        .rounded(px(self.state.theme.radii.panel))
                        .border_1()
                        .border_color(rgb(self.state.theme.colors.danger))
                        .bg(rgb(self.state.theme.colors.surface))
                        .p(px(18.))
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(self.state.theme.colors.ink))
                                .child(i18n::text("edit-conflict-title")),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(rgb(self.state.theme.colors.muted))
                                .child(i18n::text("edit-conflict-help")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    self.state
                                        .theme
                                        .danger_button(
                                            "overwrite-conflicted-edit",
                                            i18n::text("edit-conflict-overwrite"),
                                        )
                                        .on_click(cx.listener(|app, _, _, cx| {
                                            app.overwrite_conflicted_edit(cx)
                                        })),
                                )
                                .child(
                                    self.state
                                        .theme
                                        .button(
                                            "discard-conflicted-edit",
                                            i18n::text("edit-conflict-discard"),
                                            false,
                                        )
                                        .on_click(cx.listener(|app, _, _, cx| {
                                            app.discard_conflicted_edit(cx)
                                        })),
                                ),
                        ),
                );
            }
            let controls = div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    self.state
                        .theme
                        .button(
                            "reveal",
                            if pending {
                                i18n::text("cancel-reveal")
                            } else if revealed.is_some() {
                                i18n::text("hide-password")
                            } else {
                                i18n::text("reveal-password")
                            },
                            false,
                        )
                        .on_click(cx.listener(|app, _, window, cx| {
                            if app.state.session.is_pending() {
                                app.hide(cx);
                            } else {
                                app.reveal(window, cx);
                            }
                        })),
                )
                .when(
                    qr_available && !pending && !self.state.entry_edit.editing,
                    |controls| {
                        controls.child(
                            self.state
                                .theme
                                .button("show-entry-qr", i18n::text("show-qr-code"), false)
                                .debug_selector(|| "show-entry-qr".to_owned())
                                .on_click(
                                    cx.listener(|app, _, window, cx| app.show_entry_qr(window, cx)),
                                ),
                        )
                    },
                )
                .when(self.state.entry_edit.editing, |controls| {
                    controls
                        .when(!self.state.entry_edit.conflict, |controls| {
                            controls.child(
                                self.state
                                    .theme
                                    .button(
                                        "save-entry-edit",
                                        if self
                                            .state
                                            .saving
                                            .as_ref()
                                            .is_some_and(|save| save.kind == SaveKind::Edit)
                                        {
                                            i18n::text("saving-changes")
                                        } else {
                                            i18n::text("save-changes")
                                        },
                                        true,
                                    )
                                    .on_click(cx.listener(|app, _, _, cx| app.save_edit(cx))),
                            )
                        })
                        .child(
                            self.state
                                .theme
                                .button("cancel-entry-edit", i18n::text("cancel"), false)
                                .on_click(cx.listener(|app, _, _, cx| app.cancel_edit(cx))),
                        )
                })
                .when(!self.state.entry_edit.editing, |controls| {
                    controls
                        .child(
                            self.state
                                .theme
                                .button("edit-entry", i18n::text("edit-entry"), false)
                                .on_click(
                                    cx.listener(|app, _, window, cx| app.begin_edit(window, cx)),
                                ),
                        )
                        .child(
                            self.state
                                .theme
                                .button(
                                    "copy-password",
                                    if self.state.copy_pending.is_some() {
                                        i18n::text("copying-entry")
                                    } else {
                                        i18n::text("copy-entry")
                                    },
                                    true,
                                )
                                .on_click(cx.listener(|app, _, _, cx| app.copy_selected(cx))),
                        )
                })
                .when(pending, |controls| {
                    controls.child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(self.state.theme.colors.muted))
                            .child(i18n::text("esc-to-cancel")),
                    )
                });
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .child(controls)
                    .when(!self.state.entry_edit.editing, |row| {
                        row.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .when(
                                    !self.state.demo
                                        && self.state.store.is_some()
                                        && self.state.saving.is_none()
                                        && self.state.move_dialog.is_none()
                                        && self.state.copy_pending.is_none()
                                        && !pending,
                                    |actions| {
                                        actions.child(
                                            self.state
                                                .theme
                                                .button(
                                                    "move-entry",
                                                    i18n::text("move-entry"),
                                                    false,
                                                )
                                                .debug_selector(|| "move-entry".to_owned())
                                                .on_click(cx.listener(|app, _, window, cx| {
                                                    app.request_move_entry(window, cx)
                                                })),
                                        )
                                    },
                                )
                                .child(
                                    self.state
                                        .theme
                                        .danger_button("delete-entry", i18n::text("delete"))
                                        .on_click(
                                            cx.listener(|app, _, _, cx| app.request_delete(cx)),
                                        ),
                                ),
                        )
                    }),
            );
            if preview.is_some_and(|(_, omitted)| !omitted.is_empty()) {
                body = body.child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(self.state.theme.colors.muted))
                        .child(i18n::text("long-content-truncated")),
                );
            }
            detail = detail.child(body);
        } else {
            if self.store_is_loading() {
                detail = detail.child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(loading_spinner(self.state.theme.colors.accent)),
                );
            } else {
                let has_query = !self.state.query.is_empty();
                let empty_state = div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .px(px(60.))
                    .gap(px(18.))
                    .child(self.brand_mark(56., self.state.theme.colors.accent))
                    .child(div().text_size(px(30.)).child(if has_query {
                        i18n::text("no-search-results")
                    } else {
                        i18n::text("empty-store-title")
                    }))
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
                                    .w(px(208.))
                                    .on_click(cx.listener(|app, _, window, cx| {
                                        app.open_create_entry(window, cx)
                                    })),
                            )
                        },
                    );
                detail = detail.child(empty_state);
            }
        }
        detail.into_any_element()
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
