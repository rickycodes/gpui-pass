use super::*;

// Reserve room for the widest state label as the theme's text size changes.
const REVEAL_LABEL_EM: f32 = 4.;
const QR_LABEL_EM: f32 = 4.5;
const COPY_LABEL_EM: f32 = 5.25;
const SAVE_LABEL_EM: f32 = 4.5;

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
        let saving = self
            .state
            .saving
            .as_ref()
            .is_some_and(|save| save.kind == SaveKind::Edit);
        let reveal = if saving || preparing_qr || self.state.copy_pending.is_some() {
            theme.disabled_button("reveal", i18n::label(label))
        } else {
            theme
                .button("reveal", i18n::label(label), ButtonStyle::Secondary)
                .on_click(cx.listener(move |app, _, window, cx| {
                    if revealed || app.state.session.is_pending() {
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
            .child(self.copy_button(cx))
            .child(
                reveal
                    .min_w(theme.button_min_width(REVEAL_LABEL_EM))
                    .debug_selector(|| "reveal".to_owned()),
            )
            .child(self.qr_button(preparing_qr, cx));
        div().flex().flex_col().gap(px(space::SM)).child(row).child(
            if saving || self.state.entry_edit.dirty {
                self.edit_actions(saving, cx)
            } else {
                self.file_actions(cx)
            },
        )
    }

    fn copy_button(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = &self.state.theme;
        let pending = self.state.session.is_pending();
        let copy_label = if self.state.copy_pending.is_some() {
            "copying-entry"
        } else {
            "copy-entry"
        };
        let copy = if pending || self.state.copy_pending.is_some() || self.state.saving.is_some() {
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
        copy.min_w(theme.button_min_width(COPY_LABEL_EM))
            .debug_selector(|| "copy-password".to_owned())
    }

    fn qr_button(&self, preparing_qr: bool, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = &self.state.theme;
        let pending = self.state.session.is_pending();
        let qr_label = i18n::label(if preparing_qr {
            "cancel"
        } else {
            "show-qr-code"
        });
        let qr = if self.state.saving.is_none()
            && (preparing_qr || (!pending && self.state.copy_pending.is_none()))
        {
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
        qr.min_w(theme.button_min_width(QR_LABEL_EM))
            .debug_selector(|| "show-entry-qr".to_owned())
    }

    fn edit_actions(&self, saving: bool, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        let row = div().flex().flex_wrap().items_center().gap(px(space::SM));
        if !saving && self.state.entry_edit.pending_exit.is_some() {
            let buttons = row
                .child(
                    theme
                        .button(
                            "keep-editing",
                            i18n::label("keep-editing"),
                            ButtonStyle::Secondary,
                        )
                        .track_focus(&self.state.keyboard[FocusTarget::KeepEditing])
                        .debug_selector(|| "keep-editing".to_owned())
                        .on_click(cx.listener(|app, _, window, cx| app.keep_editing(window, cx))),
                )
                .child(
                    theme
                        .button(
                            "discard-changes",
                            i18n::label("discard-changes"),
                            ButtonStyle::Danger,
                        )
                        .debug_selector(|| "discard-changes".to_owned())
                        .on_click(cx.listener(|app, _, window, cx| app.discard_edit(window, cx))),
                );
            return div()
                .flex()
                .flex_col()
                .gap(px(space::SM))
                .child(buttons)
                .child(
                    status_text("unsaved-changes", i18n::label("unsaved-changes"), true)
                        .typography(theme, Type::BODY)
                        .text_color(rgb(theme.colors.muted))
                        .debug_selector(|| "unsaved-changes".to_owned()),
                );
        }
        let label = i18n::label(if saving {
            "saving-changes"
        } else {
            "save-changes"
        });
        let save = if saving || self.state.entry_edit.conflict {
            theme.disabled_button("save-entry-edit", label)
        } else {
            theme
                .button("save-entry-edit", label, ButtonStyle::Primary)
                .on_click(cx.listener(|app, _, _, cx| app.save_edit(cx)))
        };
        row.child(
            save.min_w(theme.button_min_width(SAVE_LABEL_EM))
                .debug_selector(|| "save-entry-edit".to_owned()),
        )
        .when(saving, |row| {
            row.child(
                theme
                    .button(
                        "cancel-entry-edit",
                        i18n::label("cancel"),
                        ButtonStyle::Secondary,
                    )
                    .debug_selector(|| "cancel-entry-edit".to_owned())
                    .on_click(cx.listener(|app, _, _, cx| app.hide(cx))),
            )
        })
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
            .child(action(
                "delete-entry",
                "delete",
                FocusTarget::Delete,
                Self::request_delete,
            ))
            .when(
                self.state.session.is_pending() || self.state.copy_pending.is_some(),
                |row| row.child(theme.help_text(i18n::label("esc-to-cancel")).ml_auto()),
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
