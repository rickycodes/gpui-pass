use super::*;
use crate::composer_mode::{
    CREATE_CONTENT_LABEL_HEIGHT, CREATE_OPTIONS_HEIGHT, CREATE_PANEL_MIN_HEIGHT,
};

impl PassApp {
    pub(super) fn composer_titlebar(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        self.titlebar("composer-titlebar", None, cx)
    }

    pub(super) fn composer_view(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let panel = self
            .state
            .theme
            .form_panel()
            .p(px(space::XXL))
            .min_h(px(CREATE_PANEL_MIN_HEIGHT))
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        self.state
                            .theme
                            .panel_title(i18n::label("custom-entry-title")),
                    )
                    .child(
                        self.state
                            .theme
                            .button(
                                "close-composer",
                                i18n::label(if self.state.saving.is_some() {
                                    "cancel-operation"
                                } else {
                                    "back"
                                }),
                                false,
                            )
                            .debug_selector(|| "close-composer".to_owned())
                            .on_click(cx.listener(|app, _, _, cx| app.hide(cx))),
                    ),
            )
            .child(self.state.theme.label(i18n::label("entry-name")))
            .child(self.custom_entry_name_field(window, cx))
            .when(
                self.state.composer_mode != ComposerMode::PassDefault,
                |panel| {
                    panel.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(self.state.theme.label(i18n::label("custom-entry-contents")))
                            .when(
                                self.state.composer_mode == ComposerMode::Memorable
                                    && !self.state.composer_content.is_empty(),
                                |row| {
                                    row.child(
                                        self.state
                                            .theme
                                            .button(
                                                "show-generated-qr",
                                                i18n::label("show-qr-code"),
                                                false,
                                            )
                                            .track_focus(
                                                &self.state.keyboard[FocusTarget::GeneratedQr],
                                            )
                                            .on_click(cx.listener(|app, _, window, cx| {
                                                app.show_composer_qr(window, cx)
                                            })),
                                    )
                                },
                            ),
                    )
                },
            )
            .when(
                self.state.composer_mode == ComposerMode::PassDefault,
                |panel| panel.child(div().h(px(CREATE_CONTENT_LABEL_HEIGHT))),
            )
            .child(self.composer_content_area(window, cx))
            .child(self.composer_mode_buttons(cx))
            .when(
                self.state.composer_mode == ComposerMode::Memorable,
                |panel| panel.child(self.composer_memorable_options(cx)),
            )
            .when(
                self.state.composer_mode != ComposerMode::Memorable,
                |panel| panel.child(div().h(px(CREATE_OPTIONS_HEIGHT))),
            )
            .child(self.composer_footer(cx));

        div()
            .id("composer-window")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(rgb(self.state.theme.colors.background))
            .child(self.composer_titlebar(cx))
            .child(
                self.state
                    .theme
                    .form_scroll("composer-content-scroll")
                    .role(gpui::Role::Form)
                    .aria_label(i18n::label("custom-entry-title"))
                    .child(panel),
            )
            .into_any_element()
    }
}
