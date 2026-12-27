use super::*;

impl PassApp {
    pub(super) fn entry_actions(&self, revealed: bool, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        let pending = self.state.session.is_pending();
        let label = if pending {
            "cancel-reveal"
        } else if revealed {
            "hide-password"
        } else {
            "reveal-password"
        };
        let reveal = theme
            .button("reveal", i18n::label(label), false)
            .on_click(cx.listener(|app, _, window, cx| {
                if app.state.session.is_pending() {
                    app.hide(cx);
                } else {
                    app.reveal(window, cx);
                }
            }));
        let row = div().flex().items_center().gap(px(10.)).child(reveal);
        let editing = self.state.entry_edit.editing;
        let row = if editing {
            self.edit_actions(row, cx)
        } else {
            self.access_actions(row, pending, cx)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(row.when(pending, |row| {
                row.child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(theme.colors.muted))
                        .child(i18n::label("esc-to-cancel")),
                )
            }))
            .when(!editing, |actions| actions.child(self.file_actions(cx)))
    }

    fn access_actions(&self, row: Div, pending: bool, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        let copy_label = if self.state.copy_pending.is_some() {
            "copying-entry"
        } else {
            "copy-entry"
        };
        row.when(!pending, |row| {
            row.child(
                theme
                    .button("show-entry-qr", i18n::label("show-qr-code"), false)
                    .track_focus(&self.state.keyboard[FocusTarget::EntryQr])
                    .debug_selector(|| "show-entry-qr".to_owned())
                    .on_click(cx.listener(|app, _, window, cx| app.show_entry_qr(window, cx))),
            )
        })
        .child(
            theme
                .button("edit-entry", i18n::label("edit-entry"), false)
                .track_focus(&self.state.keyboard[FocusTarget::Edit])
                .on_click(cx.listener(|app, _, window, cx| app.begin_edit(window, cx))),
        )
        .child(
            theme
                .button("copy-password", i18n::label(copy_label), true)
                .on_click(cx.listener(|app, _, _, cx| app.copy_selected(cx))),
        )
    }

    fn edit_actions(&self, row: Div, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        row.when(!self.state.entry_edit.conflict, |row| {
            let saving = self
                .state
                .saving
                .as_ref()
                .is_some_and(|save| save.kind == SaveKind::Edit);
            let label = if saving {
                "saving-changes"
            } else {
                "save-changes"
            };
            row.child(
                theme
                    .button("save-entry-edit", i18n::label(label), true)
                    .on_click(cx.listener(|app, _, _, cx| app.save_edit(cx))),
            )
        })
        .child(
            theme
                .button("cancel-entry-edit", i18n::label("cancel"), false)
                .debug_selector(|| "cancel-entry-edit".to_owned())
                .on_click(cx.listener(|app, _, _, cx| app.hide(cx))),
        )
    }

    fn file_actions(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .when(self.can_transfer_entry(), |row| {
                let action = |id: &'static str, kind| {
                    theme
                        .button(id, i18n::label(id), false)
                        .track_focus(match kind {
                            EntryTransfer::Move => &self.state.keyboard[FocusTarget::MoveEntry],
                            EntryTransfer::Duplicate => {
                                &self.state.keyboard[FocusTarget::Duplicate]
                            }
                        })
                        .debug_selector(move || id.to_owned())
                        .on_click(cx.listener(move |app, _, window, cx| {
                            app.request_transfer(kind, window, cx)
                        }))
                };
                row.child(action("move-entry", EntryTransfer::Move))
                    .child(action("duplicate-entry", EntryTransfer::Duplicate))
            })
            .child(
                theme
                    .danger_button("delete-entry", i18n::label("delete"))
                    .track_focus(&self.state.keyboard[FocusTarget::Delete])
                    .on_click(cx.listener(|app, _, window, cx| app.request_delete(window, cx))),
            )
    }

    pub(super) fn edit_conflict_panel(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = &self.state.theme;
        let overwrite = theme
            .danger_button(
                "overwrite-conflicted-edit",
                i18n::label("edit-conflict-overwrite"),
            )
            .on_click(cx.listener(|app, _, _, cx| app.overwrite_conflicted_edit(cx)));
        let discard = theme
            .button(
                "discard-conflicted-edit",
                i18n::label("edit-conflict-discard"),
                false,
            )
            .on_click(cx.listener(|app, _, _, cx| app.discard_conflicted_edit(cx)));
        let title = i18n::label("edit-conflict-title");
        let help = i18n::label("edit-conflict-help");
        div()
            .id("edit-conflict")
            .role(gpui::Role::AlertDialog)
            .aria_label(title.clone())
            .aria_description(help.clone())
            .w_full()
            .rounded(px(theme.radii.panel))
            .border_1()
            .border_color(rgb(theme.colors.danger))
            .bg(rgb(theme.colors.surface))
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                status_text("edit-conflict-title", title, true)
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme.colors.ink)),
            )
            .child(theme.help_text(help))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(overwrite)
                    .child(discard),
            )
    }
}
