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
                .button("reveal", i18n::label(label), ButtonStyle::Secondary)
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

    fn access_actions(&self, row: Div, preparing_qr: bool, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        let pending = self.state.session.is_pending();
        let copy_label = if self.state.copy_pending.is_some() {
            "copying-entry"
        } else {
            "copy-entry"
        };
        let copy = if pending || self.state.copy_pending.is_some() {
            theme.disabled_button("copy-password", i18n::label(copy_label))
        } else {
            theme
                .button(
                    "copy-password",
                    i18n::label(copy_label),
                    ButtonStyle::Secondary,
                )
                .on_click(cx.listener(|app, _, _, cx| app.copy_selected(cx)))
        };
        let qr_label = i18n::label(if preparing_qr {
            "cancel"
        } else {
            "show-qr-code"
        });
        let qr = if preparing_qr || (!pending && self.state.copy_pending.is_none()) {
            theme
                .button("show-entry-qr", qr_label, ButtonStyle::Secondary)
                .track_focus(&self.state.keyboard[FocusTarget::EntryQr])
                .on_click(cx.listener(|app, _, window, cx| {
                    if matches!(app.state.qr, QrState::PreparingEntry) {
                        app.hide(cx);
                    } else {
                        app.show_entry_qr(window, cx);
                    }
                }))
        } else {
            theme.disabled_button("show-entry-qr", qr_label)
        };
        row.child(
            copy.min_w(theme.button_min_width(COPY_LABEL_EM))
                .debug_selector(|| "copy-password".to_owned()),
        )
        .child(
            qr.min_w(theme.button_min_width(QR_LABEL_EM))
                .debug_selector(|| "show-entry-qr".to_owned()),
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
                    .button("save-entry-edit", i18n::label(label), ButtonStyle::Primary)
                    .on_click(cx.listener(|app, _, _, cx| app.save_edit(cx))),
            )
        })
        .child(
            theme
                .button(
                    "cancel-entry-edit",
                    i18n::label("cancel"),
                    ButtonStyle::Secondary,
                )
                .debug_selector(|| "cancel-entry-edit".to_owned())
                .on_click(cx.listener(|app, _, _, cx| app.hide(cx))),
        )
    }

    fn file_actions(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        let enabled = self.can_modify_entry();
        let action = |id, label, focus, handler: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let label = i18n::label(label);
            let button = if enabled {
                let style = if matches!(focus, FocusTarget::Delete) {
                    ButtonStyle::QuietDanger
                } else {
                    ButtonStyle::Quiet
                };
                theme
                    .button(id, label, style)
                    .track_focus(&self.state.keyboard[focus])
                    .on_click(cx.listener(move |app, _, window, cx| handler(app, window, cx)))
            } else {
                theme.disabled_quiet_button(id, label)
            };
            button.debug_selector(move || id.to_owned())
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(space::SM))
            .child(action(
                "edit-entry",
                "edit-entry",
                FocusTarget::Edit,
                Self::begin_edit,
            ))
            .when(!self.state.demo && self.state.store.is_some(), |row| {
                row.child(action(
                    "move-entry",
                    "move-entry",
                    FocusTarget::MoveEntry,
                    |app, window, cx| app.request_transfer(EntryTransfer::Move, window, cx),
                ))
                .child(action(
                    "duplicate-entry",
                    "duplicate-entry",
                    FocusTarget::Duplicate,
                    |app, window, cx| app.request_transfer(EntryTransfer::Duplicate, window, cx),
                ))
            })
            .when(
                self.state.session.is_pending() || self.state.copy_pending.is_some(),
                |row| row.child(theme.help_text(i18n::label("esc-to-cancel"))),
            )
            .child(
                action(
                    "delete-entry",
                    "delete",
                    FocusTarget::Delete,
                    Self::request_delete,
                )
                .ml_auto(),
            )
    }

    pub(super) fn edit_conflict_panel(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = &self.state.theme;
        let overwrite = theme
            .button(
                "overwrite-conflicted-edit",
                i18n::label("edit-conflict-overwrite"),
                ButtonStyle::Danger,
            )
            .on_click(cx.listener(|app, _, _, cx| app.overwrite_conflicted_edit(cx)));
        let discard = theme
            .button(
                "discard-conflicted-edit",
                i18n::label("edit-conflict-discard"),
                ButtonStyle::Secondary,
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
