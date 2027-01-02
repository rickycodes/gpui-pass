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
            .h(px(chrome::BADGE_HEIGHT))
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
        style.shadow(vec![gpui::BoxShadow {
            color: gpui::Hsla::from(rgb(self.colors.accent)).opacity(0.65),
            offset: Default::default(),
            blur_radius: px(0.),
            spread_radius: px(2.),
            inset: true,
        }])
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

    pub(super) fn labeled_button(
        &self,
        id: &'static str,
        text: impl Into<SharedString>,
    ) -> Stateful<Div> {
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
            .h(px(chrome::CONTROL))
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
                    .h(px(self.spacing.chrome_height.min(chrome::BADGE_HEIGHT)))
                    .rounded(px(self.radii.control.min(theme_tokens::DEFAULT_RADIUS)))
                    .border_1()
                    .border_color(self.colors.divider())
                    .bg(rgb(self.colors.shortcut_background))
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

    pub fn read_only_field(&self, field: Stateful<Div>, role: Type) -> Stateful<Div> {
        field
            .w_full()
            .p(px(self.spacing.field_padding))
            .rounded(px(self.radii.field))
            .border_1()
            .border_color(self.colors.divider())
            .bg(rgb(self.colors.background))
            .typography(self, role)
            .text_color(rgb(self.colors.ink))
    }

    pub fn list_row(
        &self,
        id: impl Into<gpui::ElementId>,
        highlight: Option<gpui::Hsla>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .w_full()
            .flex()
            .cursor_pointer()
            .map(|row| match highlight {
                Some(color) => row.bg(color),
                None => row.hover(|style| style.bg(rgb(self.colors.hover))),
            })
            .active(|style| style.bg(rgb(self.colors.accent_surface)))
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

    pub fn window_panel(&self, title: SharedString, accessory: Option<impl IntoElement>) -> Div {
        self.form_panel(640.)
            .child(self.panel_header(title).children(accessory))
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
