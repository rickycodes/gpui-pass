use super::*;

impl Theme {
    pub fn page_title(&self, text: impl Into<SharedString>) -> Div {
        div()
            .typography(self, Type::PAGE)
            .text_color(rgb(self.colors.ink))
            .child(text.into())
    }

    pub fn panel_title(&self, text: impl Into<SharedString>) -> Div {
        div()
            .typography(self, Type::PANEL)
            .text_color(rgb(self.colors.ink))
            .child(text.into())
    }

    pub fn section_title(&self, text: impl Into<SharedString>) -> Div {
        div()
            .typography(self, Type::SECTION)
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
            .typography(self, Type::LABEL)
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
        div()
            .id(id)
            .tab_index(0)
            .cursor_pointer()
            .active(|style| style.opacity(0.8))
            .focus_visible(move |style| {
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
        let colors = &self.colors;
        let hover = colors.nav_hover;
        self.labeled_button(id, text)
            .h(px(30.))
            .px(px(space::SM))
            .flex()
            .items_center()
            .rounded(px(self.radii.control))
            .typography(self, Type::BUTTON)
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
            .hover(move |style| style.bg(rgb(hover)))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    pub fn shortcut(&self, keys: impl IntoElement, label: impl Into<SharedString>) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(space::XS))
            .text_color(rgb(self.colors.muted))
            .child(
                div()
                    .px(px(space::XS))
                    .flex()
                    .items_center()
                    .h(px(self.spacing.chrome_height.min(26.)))
                    .rounded(px(self.radii.control.min(4.)))
                    .border_1()
                    .border_color(self.colors.divider())
                    .bg(rgb(self.colors.nav_background))
                    .text_color(rgb(self.colors.nav_muted))
                    .typography(self, Type::METADATA)
                    .child(keys),
            )
            .child(label.into())
    }

    pub fn label(&self, text: impl Into<SharedString>) -> Div {
        div()
            .typography(self, Type::LABEL)
            .text_color(rgb(self.colors.muted))
            .child(text.into())
    }

    pub fn help_text(&self, text: impl Into<SharedString>) -> Div {
        div()
            .typography(self, Type::SECONDARY)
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
            .typography(self, Type::PASSWORD)
            .font_features(FEATURES.clone())
    }

    pub fn back_button(&self, id: &'static str) -> Stateful<Div> {
        self.button(id, crate::i18n::label("back"), false)
            .flex_row_reverse()
            .gap(px(space::SM))
            .child(crate::icon(crate::icons::BACK, self.colors.ink))
    }

    pub fn button_min_width(&self, label_em: f32) -> gpui::Pixels {
        self.font_size(Type::BUTTON) * label_em + px(2. * self.spacing.control_horizontal + 2.)
    }

    fn button_frame(&self, button: Stateful<Div>) -> Stateful<Div> {
        button
            .flex()
            .items_center()
            .justify_center()
            .whitespace_nowrap()
            .typography(self, Type::BUTTON)
            .py(px(self.spacing.control_vertical))
            .px(px(self.spacing.control_horizontal))
            .rounded(px(self.radii.control))
            .border_1()
    }

    fn button_base(&self, id: &'static str, text: impl Into<SharedString>) -> Stateful<Div> {
        self.button_frame(self.labeled_button(id, text))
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
            colors.hover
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
            .hover(move |style| style.bg(rgb(hover)))
    }

    pub fn quiet_button(
        &self,
        id: &'static str,
        text: SharedString,
        enabled: bool,
        danger: bool,
    ) -> Stateful<Div> {
        let colors = &self.colors;
        let button = if enabled {
            let (text_color, hover, hover_text) = if danger {
                (colors.danger, colors.danger_surface_hover, colors.danger)
            } else {
                (colors.muted, colors.hover, colors.ink)
            };
            self.button_base(id, text)
                .text_color(rgb(text_color))
                .hover(move |style| style.bg(rgb(hover)).text_color(rgb(hover_text)))
        } else {
            self.disabled_button(id, text)
                .text_color(rgb(colors.placeholder))
        };
        button
            .px(px(space::MD))
            .border_color(gpui::transparent_black())
    }

    pub fn danger_button(&self, id: &'static str, text: impl Into<SharedString>) -> Stateful<Div> {
        let colors = &self.colors;
        let hover = colors.danger_surface_hover;
        self.button_base(id, text)
            .border_color(rgb(colors.danger_border))
            .bg(rgb(colors.danger_surface))
            .text_color(rgb(colors.danger))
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
            .hover(move |style| style.bg(rgb(hover)))
    }

    pub fn panel(&self) -> Div {
        div()
            .rounded(px(self.radii.panel))
            .p(px(self.spacing.panel_padding))
            .border_1()
            .border_color(self.colors.divider())
            .bg(rgb(self.colors.surface))
    }

    pub fn form_panel(&self, width: f32) -> Div {
        self.panel()
            .w(px(width))
            .max_w(px(width))
            .flex()
            .flex_col()
            .gap(px(self.spacing.section_gap))
    }

    pub fn panel_header(&self, title: SharedString) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(space::SM))
            .child(self.panel_title(title))
    }

    pub fn action_row(&self) -> Div {
        div().flex().items_center().justify_end().gap(px(space::SM))
    }

    pub fn input_field(&self, id: &'static str, focused: bool) -> Stateful<Div> {
        div()
            .id(id)
            .w_full()
            .min_w_0()
            .flex()
            .rounded(px(self.radii.field))
            .px(px(self.spacing.field_padding))
            .border_1()
            .border_color(rgb(if focused {
                self.colors.accent
            } else {
                self.colors.border
            }))
            .bg(rgb(self.colors.background))
            .cursor_text()
    }

    pub fn scrollable_form(
        &self,
        window: &gpui::Window,
        id: &'static str,
        panel: Div,
    ) -> Stateful<Div> {
        let spacing = &self.spacing;
        let available = window.viewport_size().height - px(2. * spacing.chrome_height);
        const FORM_HEIGHT: f32 = 560.;
        let compact = available < px(FORM_HEIGHT + 2. * spacing.composer_vertical);
        let inset = if compact {
            spacing.composer_vertical.min(space::LG)
        } else {
            spacing.composer_vertical
        };
        let panel = if compact {
            panel
                .p(px(spacing.panel_padding.min(space::LG)))
                .gap(px(spacing.section_gap.min(space::SM)))
        } else {
            panel.min_h(px(FORM_HEIGHT))
        };
        div()
            .id(id)
            .role(gpui::Role::Form)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .items_start()
            .justify_center()
            .px(px(spacing.composer_horizontal))
            .py(px(inset))
            .child(panel.flex_shrink_0())
    }
}
