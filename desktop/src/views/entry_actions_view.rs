use super::*;

// Reserve room for the widest state label as the theme's text size changes.
const REVEAL_LABEL_EM: f32 = 4.;
const QR_LABEL_EM: f32 = 4.5;
const COPY_LABEL_EM: f32 = 5.25;

impl PassApp {
    pub(super) fn entry_actions(&self, revealed: bool, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        let pending = self.state.session.is_pending();
        let preparing_qr = matches!(self.state.qr, QrState::PreparingEntry);
        let label = if pending && !preparing_qr {
            "cancel"
        } else if revealed {
            "hide-password"
        } else {
            "reveal-password"
        };
        let reveal = if preparing_qr || self.state.copy_pending.is_some() {
            theme.disabled_button("reveal", i18n::label(label))
        } else {
            theme
                .button("reveal", i18n::label(label), false)
                .on_click(cx.listener(|app, _, window, cx| {
                    if app.state.session.is_pending() {
                        app.hide(cx);
                    } else {
                        app.reveal(window, cx);
                    }
                }))
        };
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(space::SM))
            .child(
                reveal
                    .min_w(theme.button_min_width(REVEAL_LABEL_EM))
                    .debug_selector(|| "reveal".to_owned()),
            );
        let editing = self.state.entry_edit.editing;
        let row = if editing {
            self.edit_actions(row, cx)
        } else {
            self.access_actions(row, preparing_qr, cx)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(row)
            .when(!editing, |actions| actions.child(self.file_actions(cx)))
    }

    fn entry_action(
        &self,
        id: &'static str,
        label: &'static str,
        focus: FocusTarget,
        enabled: bool,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let theme = &self.state.theme;
        let button = if enabled {
            theme
                .button(id, i18n::label(label), false)
                .track_focus(&self.state.keyboard[focus])
                .on_click(cx.listener(move |app, _, window, cx| on_click(app, window, cx)))
        } else {
            theme.disabled_button(id, i18n::label(label))
        };
        button.debug_selector(move || id.to_owned())
    }

    fn access_actions(&self, row: Div, preparing_qr: bool, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        let pending = self.state.session.is_pending();
        let copy_label = if self.state.copy_pending.is_some() {
            "copying-entry"
        } else {
            "copy-entry"
        };
        let copy = if pending {
            theme.disabled_button("copy-password", i18n::label(copy_label))
        } else {
            theme
                .button("copy-password", i18n::label(copy_label), false)
                .on_click(cx.listener(|app, _, _, cx| app.copy_selected(cx)))
        };
        let available = !pending && self.state.copy_pending.is_none();
        let qr = self.entry_action(
            "show-entry-qr",
            if preparing_qr {
                "cancel"
            } else {
                "show-qr-code"
            },
            FocusTarget::EntryQr,
            available || preparing_qr,
            |app, window, cx| {
                if matches!(app.state.qr, QrState::PreparingEntry) {
                    app.hide(cx);
                } else {
                    app.show_entry_qr(window, cx);
                }
            },
            cx,
        );
        row.child(qr.min_w(theme.button_min_width(QR_LABEL_EM)))
            .child(self.entry_action(
                "edit-entry",
                "edit-entry",
                FocusTarget::Edit,
                available,
                Self::begin_edit,
                cx,
            ))
            .child(
                copy.min_w(theme.button_min_width(COPY_LABEL_EM))
                    .debug_selector(|| "copy-password".to_owned()),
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
        let enabled = self.can_modify_entry();
        let delete = if enabled {
            theme
                .danger_button("delete-entry", i18n::label("delete"))
                .track_focus(&self.state.keyboard[FocusTarget::Delete])
                .on_click(cx.listener(|app, _, window, cx| app.request_delete(window, cx)))
        } else {
            theme.disabled_button("delete-entry", i18n::label("delete"))
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(space::SM))
            .when(!self.state.demo && self.state.store.is_some(), |row| {
                let mut action = |id, kind, focus| {
                    self.entry_action(
                        id,
                        id,
                        focus,
                        enabled,
                        move |app, window, cx| app.request_transfer(kind, window, cx),
                        cx,
                    )
                };
                row.child(action(
                    "move-entry",
                    EntryTransfer::Move,
                    FocusTarget::MoveEntry,
                ))
                .child(action(
                    "duplicate-entry",
                    EntryTransfer::Duplicate,
                    FocusTarget::Duplicate,
                ))
            })
            .child(delete.debug_selector(|| "delete-entry".to_owned()))
            .when(
                self.state.session.is_pending() || self.state.copy_pending.is_some(),
                |row| row.child(theme.help_text(i18n::label("esc-to-cancel"))),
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
        theme
            .panel()
            .id("edit-conflict")
            .role(gpui::Role::AlertDialog)
            .aria_label(title.clone())
            .aria_description(help.clone())
            .w_full()
            .border_color(rgb(theme.colors.danger))
            .p(px(space::LG))
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(
                status_text("edit-conflict-title", title, true)
                    .typography(theme, Type::EMPHASIS)
                    .text_color(rgb(theme.colors.ink)),
            )
            .child(theme.help_text(help))
            .child(
                theme
                    .action_row()
                    .flex_wrap()
                    .child(discard)
                    .child(overwrite),
            )
    }
}
