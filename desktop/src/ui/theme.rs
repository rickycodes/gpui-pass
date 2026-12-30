use gpui::{Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};
use serde::Deserialize;
use std::{env, fs, path::PathBuf};

#[path = "theme_components.rs"]
mod theme_components;
#[path = "theme_config.rs"]
mod theme_config;
#[path = "theme_tokens.rs"]
mod theme_tokens;
#[path = "typography.rs"]
mod typography;

pub(crate) use theme_tokens::{FORM_HEIGHT, Theme, chrome, space};
pub(crate) use typography::{Type, Typography};

#[derive(Clone, Copy)]
pub(crate) enum ButtonStyle {
    Primary,
    Secondary,
    Danger,
    Destructive,
    Quiet,
    QuietDanger,
}

impl Theme {
    pub fn back_button(&self, id: &'static str) -> Stateful<Div> {
        self.button(id, crate::i18n::label("back"), ButtonStyle::Secondary)
            .flex_row_reverse()
            .gap(px(space::SM))
            .child(crate::icon(crate::icons::BACK, self.colors.ink))
    }

    pub fn button_min_width(&self, label_em: f32) -> gpui::Pixels {
        self.font_size(Type::BUTTON) * label_em + px(2. * self.spacing.control_horizontal + 2.)
    }

    pub fn button(
        &self,
        id: &'static str,
        text: SharedString,
        style: ButtonStyle,
    ) -> Stateful<Div> {
        let c = &self.colors;
        let button = self.button_frame(self.labeled_button(id, text));
        let (background, border, foreground, hover) = match style {
            ButtonStyle::Primary => (c.accent, c.accent, c.surface, c.accent_hover),
            ButtonStyle::Secondary => (c.surface, c.border, c.ink, c.hover),
            ButtonStyle::Danger => (
                c.danger_surface,
                c.danger_border,
                c.danger,
                c.danger_surface_hover,
            ),
            ButtonStyle::Destructive => (c.danger, c.danger, c.surface, c.danger_hover),
            ButtonStyle::Quiet => {
                return Self::quiet_frame(button)
                    .text_color(rgb(c.muted))
                    .hover(|s| s.bg(rgb(c.hover)).text_color(rgb(c.ink)));
            }
            ButtonStyle::QuietDanger => {
                return Self::quiet_frame(button)
                    .text_color(rgb(c.danger))
                    .hover(|s| s.bg(rgb(c.danger_surface_hover)));
            }
        };
        button
            .bg(rgb(background))
            .border_color(rgb(border))
            .text_color(rgb(foreground))
            .hover(move |s| s.bg(rgb(hover)))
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

    pub fn disabled_quiet_button(&self, id: &'static str, text: SharedString) -> Stateful<Div> {
        Self::quiet_frame(self.disabled_button(id, text)).text_color(rgb(self.colors.placeholder))
    }

    fn quiet_frame(button: Stateful<Div>) -> Stateful<Div> {
        button
            .px(px(space::MD))
            .border_color(gpui::transparent_black())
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
}
