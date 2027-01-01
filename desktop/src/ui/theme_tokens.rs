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

pub(crate) mod chrome {
    pub const CONTROL: f32 = 30.;
    pub const ICON: f32 = 20.;
    pub const BADGE_HEIGHT: f32 = 26.;
}

pub(crate) const FORM_HEIGHT: f32 = 560.;
pub(crate) const DEFAULT_RADIUS: f32 = 4.;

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

// Keep the typed palette and the accepted TOML keys in sync.
macro_rules! palette {
    ($($name:ident: $default:literal),+ $(,)?) => {
        #[derive(Clone, Debug)]
        pub struct Colors {
            $(pub $name: u32,)+
        }

        impl Default for Colors {
            fn default() -> Self {
                Self { $($name: $default,)+ }
            }
        }

        #[derive(Default, serde::Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub(super) struct ColorOverrides {
            $($name: Option<String>,)+
        }

        impl ColorOverrides {
            pub(super) fn apply(self, colors: &mut Colors) -> Result<(), String> {
                $(if let Some(value) = self.$name {
                    colors.$name = super::theme_config::parse_color(stringify!($name), &value)?;
                })+
                Ok(())
            }
        }
    };
}

palette! {
    background: 0x1c1f21,
    surface: 0x262a2c,
    ink: 0xeff2f1,
    muted: 0xadb6b5,
    border: 0x495152,
    accent: 0x88d6b4,
    accent_hover: 0xa1e3c6,
    accent_surface: 0x29483d,
    danger: 0xff9696,
    danger_border: 0x90494f,
    danger_surface: 0x46292e,
    danger_surface_hover: 0x573137,
    danger_hover: 0xffadad,
    hover: 0x353b3d,
    placeholder: 0x909b9b,
    nav_border: 0x495152,
    nav_highlight: 0x3c4749,
    nav_muted: 0xadb6b5,
    nav_selected: 0x88d6b4,
    nav_background: 0x1e2224,
    nav_foreground: 0xeff2f1,
    nav_hover: 0x353b3d,
    shortcut_background: 0x141718,
    selection: 0x88d6b459,
}

impl Colors {
    pub(crate) fn divider(&self) -> gpui::Hsla {
        gpui::Hsla::from(gpui::rgb(self.border)).opacity(0.55)
    }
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
        const DEFAULT_SANS: &str = "Space Grotesk";
        const DEFAULT_MONO: &str = "JetBrains Mono";

        Self {
            colors: Default::default(),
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
                control: DEFAULT_RADIUS,
                panel: DEFAULT_RADIUS,
                field: DEFAULT_RADIUS,
            },
            ui_font: DEFAULT_SANS.into(),
            title_font: DEFAULT_SANS.into(),
            mono_font: DEFAULT_MONO.into(),
            font_size_offset: 1.,
        }
    }
}
