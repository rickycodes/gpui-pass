use super::{FontWeight, Styled, Theme, px};

#[derive(Clone, Copy)]
enum Family {
    Ui,
    Title,
    Mono,
}

/// Sizes are logical pixels before the theme offset. Line heights stay fixed
/// so scaling text doesn't shift controls or change editor row geometry.
#[derive(Clone, Copy)]
pub(crate) struct Type {
    family: Family,
    size: f32,
    pub line_height: f32,
    weight: FontWeight,
}

impl Type {
    pub const PAGE: Self = Self::new(Family::Title, 29., 40., FontWeight::SEMIBOLD);
    pub const PANEL: Self = Self::new(Family::Title, 23., 32., FontWeight::SEMIBOLD);
    pub const SECTION: Self = Self::new(Family::Ui, 17., 24., FontWeight::SEMIBOLD);
    pub const BRAND: Self = Self::new(Family::Ui, 22., 28., FontWeight::MEDIUM);
    pub const BODY: Self = Self::new(Family::Ui, 14., 22., FontWeight::NORMAL);
    pub const EMPHASIS: Self = Self {
        weight: FontWeight::MEDIUM,
        ..Self::BODY
    };
    pub const BUTTON: Self = Self::new(Family::Ui, 13., 18., FontWeight::MEDIUM);
    pub const SECONDARY: Self = Self::new(Family::Ui, 12., 18., FontWeight::NORMAL);
    pub const LABEL: Self = Self::new(Family::Ui, 11., 16., FontWeight::SEMIBOLD);
    pub const CAPTION: Self = Self::new(Family::Ui, 10., 16., FontWeight::NORMAL);
    pub const PASSWORD: Self = Self::new(Family::Mono, 18., 26., FontWeight::NORMAL);
    pub const INPUT: Self = Self::new(Family::Mono, 13., 20., FontWeight::NORMAL);
    pub const METADATA: Self = Self::new(Family::Mono, 12., 18., FontWeight::NORMAL);
    pub const COUNTER: Self = Self::new(Family::Mono, 10., 16., FontWeight::NORMAL);

    const fn new(family: Family, size: f32, line_height: f32, weight: FontWeight) -> Self {
        Self {
            family,
            size,
            line_height,
            weight,
        }
    }
}

impl Theme {
    pub(super) fn font_size(&self, role: Type) -> gpui::Pixels {
        px(role.size + self.font_size_offset)
    }
}

pub(crate) trait Typography: Styled {
    fn typography(self, theme: &Theme, role: Type) -> Self {
        let family = match role.family {
            Family::Ui => &theme.ui_font,
            Family::Title => &theme.title_font,
            Family::Mono => &theme.mono_font,
        };
        self.font_family(family.clone())
            .text_size(theme.font_size(role))
            .line_height(px(role.line_height))
            .font_weight(role.weight)
    }
}

impl<T: Styled> Typography for T {}
