use super::*;
use crate::composer_mode::{CREATE_OPTIONS_HEIGHT, CREATE_PANEL_MIN_HEIGHT};

impl PassApp {
    pub(super) fn composer_titlebar(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        self.titlebar("composer-titlebar", None, cx)
    }

    pub(super) fn composer_view(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.state.theme;
        let panel = theme
            .form_panel(640.)
            .min_h(px(CREATE_PANEL_MIN_HEIGHT))
            .flex_shrink_0()
            .child(
                theme.panel_header(i18n::label("custom-entry-title")).child(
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
            .child(if self.state.composer_mode == ComposerMode::PassDefault {
                div().h(px(Type::LABEL.line_height))
            } else {
                theme.label(i18n::label("custom-entry-contents"))
            })
            .child(self.composer_content_area(window, cx))
            .child(self.composer_mode_buttons(cx))
            .child(div().min_h(px(CREATE_OPTIONS_HEIGHT)).when(
                self.state.composer_mode == ComposerMode::Memorable,
                |options| options.child(self.composer_memorable_options(cx)),
            ))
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
