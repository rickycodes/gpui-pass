/// Layout spacing in logical pixels. Component dimensions and hit targets
/// are independent of this scale.
pub(crate) mod space {
    pub const XXS: f32 = 2.;
    pub const XS: f32 = 4.;
    pub const SM: f32 = 8.;
    pub const MD: f32 = 12.;
    pub const LG: f32 = 16.;
    pub const XL: f32 = 24.;
    pub const XXL: f32 = 32.;
    pub const XXXL: f32 = 48.;
}

/// App-owned design tokens. Keep GPUI styling decisions here so a user theme
/// loader can replace these defaults without changing view construction.
#[derive(Clone, Debug)]
pub struct Theme {
    pub colors: Colors,
    pub spacing: Spacing,
    pub radii: Radii,
    pub ui_font: gpui::SharedString,
    pub title_font: gpui::SharedString,
    pub mono_font: gpui::SharedString,
    pub font_size_offset: f32,
}

impl Theme {
    pub fn font_size(&self, base: f32) -> gpui::Pixels {
        gpui::px(base + self.font_size_offset)
    }

    pub fn button_min_width(&self, label_em: f32) -> gpui::Pixels {
        self.font_size(13.) * label_em + gpui::px(2. * self.spacing.control_horizontal + 2.)
    }
}

#[derive(Clone, Debug)]
pub struct Colors {
    pub background: u32,
    pub surface: u32,
    pub ink: u32,
    pub muted: u32,
    pub border: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_surface: u32,
    pub danger: u32,
    pub danger_border: u32,
    pub danger_surface: u32,
    pub danger_surface_hover: u32,
    pub danger_hover: u32,
    pub hover: u32,
    pub placeholder: u32,
    pub nav_border: u32,
    pub nav_highlight: u32,
    pub nav_muted: u32,
    pub nav_selected: u32,
    pub nav_background: u32,
    pub nav_foreground: u32,
    pub nav_hover: u32,
    pub selection: u32,
}

#[derive(Clone, Debug)]
pub struct Spacing {
    pub control_vertical: f32,
    pub control_horizontal: f32,
    pub panel_padding: f32,
    pub field_padding: f32,
    pub chrome_height: f32,
    pub content_horizontal: f32,
    pub content_vertical: f32,
    pub composer_horizontal: f32,
    pub composer_vertical: f32,
    pub footer_horizontal: f32,
    pub section_gap: f32,
}

#[derive(Clone, Debug)]
pub struct Radii {
    pub control: f32,
    pub panel: f32,
    pub field: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            colors: Colors {
                background: 0x20242b,
                surface: 0x292f38,
                ink: 0xe5e9f0,
                muted: 0xa8b0bd,
                border: 0x424a57,
                accent: 0x82c7a5,
                accent_hover: 0x6fb995,
                accent_surface: 0x34463e,
                danger: 0xf08080,
                danger_border: 0x7c4147,
                danger_surface: 0x452e34,
                danger_surface_hover: 0x53383e,
                danger_hover: 0xe2797a,
                hover: 0x303640,
                placeholder: 0x858f9e,
                nav_border: 0x424a57,
                nav_highlight: 0x34463e,
                nav_muted: 0xa8b0bd,
                nav_selected: 0xe5e9f0,
                nav_background: 0x181c22,
                nav_foreground: 0xe5e9f0,
                nav_hover: 0x303640,
                selection: 0x82c7a566,
            },
            spacing: Spacing {
                control_vertical: 10.,
                control_horizontal: 22.,
                panel_padding: space::XL,
                field_padding: space::MD,
                chrome_height: 48.,
                content_horizontal: space::XXL + space::SM,
                content_vertical: space::XXL,
                composer_horizontal: space::XXL,
                composer_vertical: space::XXXL,
                footer_horizontal: space::XL,
                section_gap: space::LG,
            },
            radii: Radii {
                control: 4.,
                panel: 4.,
                field: 4.,
            },
            ui_font: "Space Grotesk".into(),
            title_font: "Sofia Sans Extra Condensed".into(),
            mono_font: "JetBrains Mono".into(),
            font_size_offset: 1.,
        }
    }
}
