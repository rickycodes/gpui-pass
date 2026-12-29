use super::*;
use crate::{FluentArgs, i18n};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ThemeOverrides {
    colors: ColorOverrides,
    spacing: SpacingOverrides,
    radii: RadiusOverrides,
    typography: TypographyOverrides,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct TypographyOverrides {
    ui_font: Option<String>,
    title_font: Option<String>,
    mono_font: Option<String>,
    font_size_offset: Option<f32>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ColorOverrides {
    background: Option<String>,
    surface: Option<String>,
    ink: Option<String>,
    muted: Option<String>,
    border: Option<String>,
    accent: Option<String>,
    accent_hover: Option<String>,
    accent_surface: Option<String>,
    danger: Option<String>,
    danger_border: Option<String>,
    danger_surface: Option<String>,
    danger_surface_hover: Option<String>,
    danger_hover: Option<String>,
    hover: Option<String>,
    placeholder: Option<String>,
    nav_border: Option<String>,
    nav_highlight: Option<String>,
    nav_muted: Option<String>,
    nav_selected: Option<String>,
    nav_background: Option<String>,
    nav_foreground: Option<String>,
    nav_hover: Option<String>,
    selection: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SpacingOverrides {
    control_height: Option<f32>,
    control_vertical: Option<f32>,
    control_horizontal: Option<f32>,
    panel_padding: Option<f32>,
    field_padding: Option<f32>,
    chrome_height: Option<f32>,
    content_horizontal: Option<f32>,
    content_vertical: Option<f32>,
    composer_horizontal: Option<f32>,
    composer_vertical: Option<f32>,
    footer_horizontal: Option<f32>,
    section_gap: Option<f32>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RadiusOverrides {
    control: Option<f32>,
    panel: Option<f32>,
    field: Option<f32>,
}

fn report_theme_error(id: &str, path: &std::path::Path, error: String) {
    let mut args = FluentArgs::new();
    args.set("path", path.to_string_lossy());
    args.set("error", error);
    eprintln!("{}", i18n::text_with_args(id, &args));
}

impl Theme {
    /// Load the optional user theme over the built-in defaults. Invalid files
    /// are ignored as a whole so partial parsing cannot leave a mixed theme.
    pub fn load_user(cx: &gpui::App) -> Self {
        let Some(path) = theme_config_path() else {
            return Self::default();
        };
        let source = match fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(error) => {
                report_theme_error("theme-read-failed", &path, error.to_string());
                return Self::default();
            }
        };
        let result = toml::from_str::<ThemeOverrides>(&source)
            .map_err(|error| error.to_string())
            .and_then(|overrides| {
                Self::from_overrides(overrides, || cx.text_system().all_font_names())
            });
        match result {
            Ok(theme) => theme,
            Err(error) => {
                report_theme_error("theme-invalid", &path, error);
                Self::default()
            }
        }
    }

    fn from_overrides(
        overrides: ThemeOverrides,
        font_names: impl FnOnce() -> Vec<String>,
    ) -> Result<Self, String> {
        let mut theme = Self::default();
        macro_rules! color {
            ($field:ident) => {
                if let Some(value) = overrides.colors.$field {
                    theme.colors.$field = parse_color(stringify!($field), &value)?;
                }
            };
        }
        color!(background);
        color!(surface);
        color!(ink);
        color!(muted);
        color!(border);
        color!(accent);
        color!(accent_hover);
        color!(accent_surface);
        color!(danger);
        color!(danger_border);
        color!(danger_surface);
        color!(danger_surface_hover);
        color!(danger_hover);
        color!(hover);
        color!(placeholder);
        color!(nav_border);
        color!(nav_highlight);
        color!(nav_muted);
        color!(nav_selected);
        color!(nav_background);
        color!(nav_foreground);
        color!(nav_hover);
        color!(selection);

        macro_rules! apply_metric {
            ($group:ident.$field:ident, $min:literal, $max:literal) => {
                metric(
                    &mut theme.$group.$field,
                    overrides.$group.$field,
                    concat!(stringify!($group), ".", stringify!($field)),
                    $min,
                    $max,
                )?;
            };
        }
        // Older themes specify the whole height, including the line and borders.
        if let Some(height) = overrides.spacing.control_height {
            let height = checked_metric(height, "spacing.control_height", 24., 80.)?;
            theme.spacing.control_vertical = (height - Type::BUTTON.line_height - 2.) / 2.;
        }
        apply_metric!(spacing.control_vertical, 0.0, 30.0);
        apply_metric!(spacing.control_horizontal, 0.0, 48.0);
        apply_metric!(spacing.panel_padding, 0.0, 64.0);
        apply_metric!(spacing.field_padding, 0.0, 32.0);
        apply_metric!(spacing.chrome_height, 24.0, 120.0);
        apply_metric!(spacing.content_horizontal, 0.0, 96.0);
        apply_metric!(spacing.content_vertical, 0.0, 96.0);
        apply_metric!(spacing.composer_horizontal, 0.0, 96.0);
        apply_metric!(spacing.composer_vertical, 0.0, 96.0);
        apply_metric!(spacing.footer_horizontal, 0.0, 96.0);
        apply_metric!(spacing.section_gap, 0.0, 48.0);
        apply_metric!(radii.control, 0.0, 32.0);
        apply_metric!(radii.panel, 0.0, 32.0);
        apply_metric!(radii.field, 0.0, 32.0);

        let TypographyOverrides {
            ui_font,
            title_font,
            mono_font,
            font_size_offset,
        } = overrides.typography;
        metric(
            &mut theme.font_size_offset,
            font_size_offset,
            "typography.font_size_offset",
            0.,
            3.,
        )?;
        if ui_font.is_some() || title_font.is_some() || mono_font.is_some() {
            let families = font_names();
            for (name, value, target) in [
                ("ui_font", ui_font, &mut theme.ui_font),
                ("title_font", title_font, &mut theme.title_font),
                ("mono_font", mono_font, &mut theme.mono_font),
            ] {
                let Some(value) = value else { continue };
                if value.trim().is_empty() || value.contains(char::is_control) {
                    let mut args = FluentArgs::new();
                    args.set("name", name);
                    return Err(i18n::text_with_args("theme-font-invalid", &args));
                }
                if let Some(family) = families
                    .iter()
                    .find(|f| f.eq_ignore_ascii_case(value.trim()))
                {
                    *target = SharedString::from(family);
                }
            }
        }
        Ok(theme)
    }
}

fn parse_color(name: &str, value: &str) -> Result<u32, String> {
    let digits = value.strip_prefix('#').unwrap_or(value);
    let expected_len = if name == "selection" { 8 } else { 6 };
    if digits.len() == expected_len
        && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
        && let Ok(color) = u32::from_str_radix(digits, 16)
    {
        return Ok(color);
    }
    let format = if expected_len == 8 {
        "#RRGGBBAA"
    } else {
        "#RRGGBB"
    };
    let mut args = FluentArgs::new();
    args.set("name", name);
    args.set("format", format);
    Err(i18n::text_with_args("theme-color-format", &args))
}

fn metric(
    target: &mut f32,
    value: Option<f32>,
    name: &str,
    min: f32,
    max: f32,
) -> Result<(), String> {
    if let Some(value) = value {
        *target = checked_metric(value, name, min, max)?;
    }
    Ok(())
}

fn checked_metric(value: f32, name: &str, min: f32, max: f32) -> Result<f32, String> {
    if (min..=max).contains(&value) {
        return Ok(value);
    }
    let mut args = FluentArgs::new();
    args.set("name", name);
    args.set("min", min);
    args.set("max", max);
    Err(i18n::text_with_args("theme-metric-range", &args))
}

fn theme_config_path() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|directory| directory.join("gpui-pass").join("theme.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Result<Theme, String> {
        let overrides = toml::from_str(source).map_err(|e| e.to_string())?;
        Theme::from_overrides(overrides, || vec!["Fira Sans".into(), "Fira Mono".into()])
    }

    #[test]
    fn typography_uses_available_families_and_falls_back_independently() {
        let theme =
            parse("[typography]\nui_font = ' Fira Sans '\nmono_font = 'fira mono'").unwrap();
        assert_eq!(theme.ui_font.as_str(), "Fira Sans");
        assert_eq!(theme.mono_font.as_str(), "Fira Mono");

        let theme = parse(
            "[colors]\nink = '#123456'\n[typography]\nui_font = 'Missing'\nmono_font = 'Fira Mono'",
        )
        .unwrap();
        assert_eq!(theme.ui_font, Theme::default().ui_font);
        assert_eq!(theme.mono_font.as_str(), "Fira Mono");
        assert_eq!(theme.colors.ink, 0x123456);

        let theme = parse("[typography]\ntitle_font = 'fira sans'").unwrap();
        assert_eq!(theme.title_font.as_str(), "Fira Sans");
        assert_eq!(theme.ui_font, Theme::default().ui_font);
        assert_eq!(theme.mono_font, Theme::default().mono_font);
    }

    #[test]
    fn padding_overrides_legacy_height_and_text_scales_independently() {
        let theme = parse("[spacing]\ncontrol_height = 48").unwrap();
        assert_eq!(theme.spacing.control_vertical, 14.);
        let theme = parse("[spacing]\ncontrol_height = 48\ncontrol_vertical = 8\ncontrol_horizontal = 24\n[typography]\nfont_size_offset = 2").unwrap();
        assert_eq!(theme.spacing.control_vertical, 8.);
        assert_eq!(theme.spacing.control_horizontal, 24.);
        assert_eq!(theme.font_size(Type::BUTTON), px(15.));
        assert!(parse("[spacing]\ncontrol_vertical = -1").is_err());
        assert!(parse("[typography]\nfont_size_offset = nan").is_err());
    }

    #[test]
    fn malformed_typography_rejects_the_theme() {
        for invalid in [
            "ui_font = '  '",
            "title_font = ''",
            "mono_font = \"line\\nbreak\"",
            "font = 'Unknown'",
        ] {
            assert!(parse(&format!("[typography]\n{invalid}")).is_err());
        }
    }
}
