use super::*;
use crate::composer_mode::CREATE_CONTENT_HEIGHT;

// Reserve the longest label, “Generate & Save”, across modes and progress states.
const SAVE_LABEL_EM: f32 = 9.5;

impl PassApp {
    pub(super) fn composer_content_area(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.state.theme;
        let content = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .h(px(Type::LABEL.line_height
                + space::SM
                + CREATE_CONTENT_HEIGHT));
        if self.state.composer_mode == ComposerMode::PassDefault {
            content
                .child(
                    status_text(
                        "pass-default-hint",
                        composer_mode::PASS_DEFAULT_HINT.clone(),
                        false,
                    )
                    .w_full()
                    .rounded(px(theme.radii.field))
                    .border_1()
                    .border_color(theme.colors.divider())
                    .bg(rgb(theme.colors.background))
                    .p(px(theme.spacing.field_padding))
                    .typography(theme, Type::BODY)
                    .text_color(rgb(theme.colors.ink)),
                )
                .into_any_element()
        } else {
            content
                .child(theme.label(i18n::label("custom-entry-contents")))
                .child(
                    div()
                        .id("create-entry-content")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(self.composer_content_field(window, cx)),
                )
                .into_any_element()
        }
    }

    pub(super) fn composer_mode_buttons(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let modes = [
            (
                ComposerMode::PassDefault,
                "mode-pass-default",
                "pass-default",
            ),
            (ComposerMode::New, "mode-new", "manual-entry"),
            (
                ComposerMode::Memorable,
                "mode-memorable",
                "memorable-phrase",
            ),
        ];
        let theme = &self.state.theme;
        let colors = &theme.colors;
        let buttons = modes.into_iter().map(|(mode, id, label)| {
            let selected = self.state.composer_mode == mode;
            let label = i18n::label(label);
            theme
                .control(id)
                .role(gpui::Role::RadioButton)
                .aria_label(label.clone())
                .aria_toggled(selected.into())
                .debug_selector(move || id.to_owned())
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .py(px((theme.spacing.control_vertical - space::XXS).max(0.)))
                .rounded(px(theme.radii.control))
                .typography(theme, Type::BUTTON)
                .text_color(rgb(colors.muted))
                .when(selected, |segment| {
                    segment
                        .bg(rgb(colors.accent_surface))
                        .text_color(rgb(colors.accent))
                })
                .when(!selected, |segment| {
                    segment.hover(|style| style.bg(rgb(colors.hover)).text_color(rgb(colors.ink)))
                })
                .child(label)
                .on_click(cx.listener(move |app, _, _, cx| app.select_composer_mode(mode, cx)))
        });
        div()
            .id("composer-mode")
            .role(gpui::Role::RadioGroup)
            .aria_label(i18n::label("composer-mode"))
            .w_full()
            .flex()
            .p(px(space::XXS))
            .gap(px(space::XXS))
            .rounded(px(theme.radii.control))
            .border_1()
            .border_color(theme.colors.divider())
            .bg(rgb(colors.background))
            .children(buttons)
    }

    pub(super) fn composer_memorable_options(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(self.state.theme.spacing.section_gap))
            .child(self.composer_strength(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(self.state.theme.spacing.section_gap))
                    .child(self.composer_toggle(
                        "toggle-composer-digits",
                        self.state.generation_digits,
                        true,
                        "append-digit",
                        cx,
                    ))
                    .child(self.composer_toggle(
                        "toggle-composer-separators",
                        self.state.generation_separators,
                        false,
                        "separate-words",
                        cx,
                    )),
            )
    }

    fn composer_toggle(
        &self,
        id: &'static str,
        checked: bool,
        toggle_digits: bool,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let label = i18n::label(label);
        self.state
            .theme
            .control(id)
            .role(gpui::Role::CheckBox)
            .aria_label(label.clone())
            .aria_toggled(checked.into())
            .flex()
            .items_center()
            .gap(px(space::SM))
            .typography(&self.state.theme, Type::SECONDARY)
            .text_color(rgb(self.state.theme.colors.muted))
            .hover(|style| style.text_color(rgb(self.state.theme.colors.ink)))
            .on_click(cx.listener(move |app, _, _, cx| {
                if toggle_digits {
                    app.state.generation_digits = !app.state.generation_digits;
                } else {
                    app.state.generation_separators = !app.state.generation_separators;
                }
                cx.notify();
            }))
            .child(
                div()
                    .size(px(22.))
                    .rounded(px(self.state.theme.radii.control))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_2()
                    .border_color(rgb(if checked {
                        self.state.theme.colors.accent
                    } else {
                        self.state.theme.colors.border
                    }))
                    .bg(rgb(if checked {
                        self.state.theme.colors.accent_surface
                    } else {
                        self.state.theme.colors.background
                    }))
                    .when(checked, |checkbox| {
                        checkbox.child(icon(icons::CHECK, self.state.theme.colors.accent))
                    }),
            )
            .child(label)
            .into_any_element()
    }

    pub(super) fn composer_footer(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        let mut footer = theme.action_row().mt_auto();
        if self.state.composer_mode == ComposerMode::Memorable {
            let label = i18n::label("show-qr-code");
            let qr = if self.state.composer_content.is_empty() {
                theme.disabled_button("show-generated-qr", label)
            } else {
                theme
                    .button("show-generated-qr", label, false)
                    .track_focus(&self.state.keyboard[FocusTarget::GeneratedQr])
                    .on_click(cx.listener(|app, _, window, cx| app.show_composer_qr(window, cx)))
            };
            footer = footer.child(qr).child(
                self.state
                    .theme
                    .button("generate-into-contents", i18n::label("generate"), false)
                    .on_click(cx.listener(|app, _, _, cx| app.generate_into_contents(cx))),
            );
        }
        let save_label = if let Some(save) = &self.state.saving {
            if save.kind.generates_password() {
                i18n::label("custom-entry-generating")
            } else {
                i18n::label("custom-entry-saving")
            }
        } else if self.state.composer_mode == ComposerMode::PassDefault {
            i18n::label("custom-entry-generate-save")
        } else {
            i18n::label("custom-entry-save")
        };
        footer.child(
            self.state
                .theme
                .button("save-entry", save_label, true)
                .min_w(theme.button_min_width(SAVE_LABEL_EM))
                .debug_selector(|| "save-entry".to_owned())
                .track_focus(&self.state.keyboard[FocusTarget::Save])
                .on_click(cx.listener(|app, _, window, cx| app.save_entry(window, cx))),
        )
    }
}
