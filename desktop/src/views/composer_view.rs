use super::*;
use crate::composer_mode::CREATE_OPTIONS_HEIGHT;

impl PassApp {
    pub(super) fn composer_view(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.state.theme;
        let back = if self.state.saving.is_some() {
            theme.button(
                "close-composer",
                i18n::label("cancel-operation"),
                ButtonStyle::Secondary,
            )
        } else {
            theme.back_button("close-composer")
        };
        let back = back
            .debug_selector(|| "close-composer".to_owned())
            .on_click(cx.listener(|app, _, _, cx| app.hide(cx)));
        let title = i18n::label("custom-entry-title");
        let panel = theme
            .window_panel(title.clone(), Some(back))
            .child(theme.label(i18n::label("entry-name")))
            .child(self.custom_entry_name_field(window, cx))
            .child(self.composer_mode_buttons(cx))
            .child(self.composer_content_area(window, cx))
            .child(div().min_h(px(CREATE_OPTIONS_HEIGHT)).when(
                self.state.composer_mode == ComposerMode::Memorable,
                |options| options.child(self.composer_memorable_options(cx)),
            ))
            .child(self.composer_footer(cx));

        let form = theme
            .scrollable_form(window, "composer-content-scroll", panel)
            .aria_label(title);
        self.form_window("composer-window", form, cx)
            .into_any_element()
    }
}
