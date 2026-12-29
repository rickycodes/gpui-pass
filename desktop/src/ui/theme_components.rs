use super::*;

impl Theme {
    pub fn page_title(&self, text: impl Into<SharedString>) -> Div {
        div()
            .font_family(self.title_font.clone())
            .text_size(self.font_size(36.))
            .line_height(px(40.))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(self.colors.ink))
            .child(text.into())
    }

    pub fn panel_title(&self, text: impl Into<SharedString>) -> Div {
        self.page_title(text)
            .text_size(self.font_size(28.))
            .line_height(px(32.))
    }

    pub fn section_title(&self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(self.font_size(16.))
            .line_height(px(24.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(self.colors.ink))
            .child(text.into())
    }

    pub fn status_badge(&self, text: impl Into<SharedString>) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(space::XS))
            .h(px(26.))
            .px(px(space::SM))
            .rounded(px(self.radii.control))
            .bg(rgb(self.colors.accent_surface))
            .text_size(self.font_size(11.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(self.colors.accent))
            .child(
                div()
                    .size(px(5.))
                    .rounded_full()
                    .bg(rgb(self.colors.accent)),
            )
            .child(text.into())
    }

    pub fn list_focus(&self, style: gpui::StyleRefinement) -> gpui::StyleRefinement {
        style
            .border_2()
            .border_color(gpui::Hsla::from(rgb(self.colors.accent)).opacity(0.65))
    }

    pub fn control(&self, id: &'static str) -> Stateful<Div> {
        let color = gpui::Hsla::from(rgb(self.colors.ink));
        div().id(id).tab_index(0).focus_visible(move |style| {
            style
                .border_color(color.opacity(0.75))
                .shadow(vec![gpui::BoxShadow {
                    color: color.opacity(0.5),
                    offset: Default::default(),
                    blur_radius: px(1.),
                    spread_radius: px(2.),
                    inset: false,
                }])
        })
    }

    fn labeled_button(&self, id: &'static str, text: impl Into<SharedString>) -> Stateful<Div> {
        let text = text.into();
        self.control(id)
            .role(gpui::Role::Button)
            .aria_label(text.clone())
            .child(text)
    }

    pub fn nav_link(
        &self,
        id: &'static str,
        text: impl Into<SharedString>,
        active: bool,
    ) -> Stateful<Div> {
        let colors = self.colors.clone();
        self.labeled_button(id, text)
            .h(px(30.))
            .px(px(space::SM))
            .flex()
            .items_center()
            .rounded(px(self.radii.control))
            .text_size(self.font_size(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if active {
                colors.nav_selected
            } else {
                colors.nav_foreground
            }))
            .bg(rgb(if active {
                colors.nav_hover
            } else {
                colors.nav_background
            }))
            .cursor_pointer()
            .hover(move |style| style.bg(rgb(colors.nav_hover)))
    }

    pub fn shortcut(&self, keys: SharedString, label: impl Into<SharedString>) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(space::SM))
            .text_color(rgb(self.colors.muted))
            .child(
                div()
                    .px(px(space::XS))
                    .flex()
                    .items_center()
                    .h(px(self.spacing.chrome_height.min(26.)))
                    .rounded(px(self.radii.control.min(4.)))
                    .border_1()
                    .border_color(rgb(self.colors.border))
                    .font_family(self.mono_font.clone())
                    .text_size(self.font_size(13.))
                    .child(keys),
            )
            .child(label.into())
    }

    pub fn label(&self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(self.font_size(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(self.colors.muted))
            .child(text.into())
    }

    pub fn help_text(&self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(self.font_size(12.))
            .line_height(px(18.))
            .text_color(rgb(self.colors.muted))
            .child(text.into())
    }

    pub fn secret_text(&self, id: &'static str) -> Stateful<Div> {
        // Keep password punctuation distinct even with programming fonts.
        static FEATURES: std::sync::LazyLock<gpui::FontFeatures> = std::sync::LazyLock::new(|| {
            gpui::FontFeatures(std::sync::Arc::new(vec![
                ("calt".into(), 0),
                ("liga".into(), 0),
            ]))
        });
        div()
            .id(id)
            .font_family(self.mono_font.clone())
            .font_features(FEATURES.clone())
            .text_size(self.font_size(18.))
            .line_height(px(26.))
    }

    pub(super) const BUTTON_LINE_HEIGHT: f32 = 18.;

    fn button_frame(&self, button: Stateful<Div>) -> Stateful<Div> {
        button
            .flex()
            .items_center()
            .justify_center()
            .whitespace_nowrap()
            .line_height(px(Self::BUTTON_LINE_HEIGHT))
            .py(px(self.spacing.control_vertical))
            .px(px(self.spacing.control_horizontal))
            .rounded(px(self.radii.control))
            .border_1()
            .font_weight(FontWeight::MEDIUM)
    }

    fn button_base(&self, id: &'static str, text: impl Into<SharedString>) -> Stateful<Div> {
        self.button_frame(self.labeled_button(id, text))
            .cursor_pointer()
    }

    pub fn disabled_button(&self, id: &'static str, text: SharedString) -> Stateful<Div> {
        self.button_frame(
            div()
                .id(id)
                .role(gpui::Role::Button)
                .aria_label(text.clone())
                .a11y_synthetic_children(|tree| tree.parent_node().set_disabled())
                .child(text),
        )
        .border_color(rgb(self.colors.border))
        .bg(rgb(self.colors.surface))
        .text_color(rgb(self.colors.muted))
        .text_size(self.font_size(13.))
    }

    pub fn button(
        &self,
        id: &'static str,
        text: impl Into<SharedString>,
        primary: bool,
    ) -> Stateful<Div> {
        let colors = &self.colors;
        let hover = if primary {
            colors.accent_hover
        } else {
            colors.accent_surface
        };
        self.button_base(id, text)
            .border_color(rgb(if primary {
                colors.accent
            } else {
                colors.border
            }))
            .bg(rgb(if primary {
                colors.accent
            } else {
                colors.surface
            }))
            .text_color(rgb(if primary { colors.surface } else { colors.ink }))
            .text_size(self.font_size(13.))
            .hover(move |style| style.bg(rgb(hover)))
    }

    pub fn danger_button(&self, id: &'static str, text: impl Into<SharedString>) -> Stateful<Div> {
        let colors = &self.colors;
        let hover = colors.danger_surface_hover;
        self.button_base(id, text)
            .border_color(rgb(colors.danger_border))
            .bg(rgb(colors.danger_surface))
            .text_color(rgb(colors.danger))
            .text_size(self.font_size(12.))
            .hover(move |style| style.bg(rgb(hover)))
    }

    pub fn destructive_button(
        &self,
        id: &'static str,
        text: impl Into<SharedString>,
    ) -> Stateful<Div> {
        let colors = &self.colors;
        let hover = colors.danger_hover;
        self.button_base(id, text)
            .border_color(rgb(colors.danger))
            .bg(rgb(colors.danger))
            .text_color(rgb(colors.surface))
            .text_size(self.font_size(12.))
            .hover(move |style| style.bg(rgb(hover)))
    }

    pub fn panel(&self) -> Div {
        div()
            .rounded(px(self.radii.panel))
            .p(px(self.spacing.panel_padding))
            .border_1()
            .border_color(rgb(self.colors.border))
            .bg(rgb(self.colors.surface))
    }

    pub fn form_panel(&self) -> Div {
        self.panel()
            .w(px(640.))
            .max_w(px(640.))
            .flex()
            .flex_col()
            .gap(px(self.spacing.section_gap))
    }

    pub fn form_scroll(&self, id: &'static str) -> Stateful<Div> {
        div()
            .id(id)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .items_start()
            .justify_center()
            .px(px(self.spacing.composer_horizontal))
            .py(px(self.spacing.composer_vertical))
    }
}
