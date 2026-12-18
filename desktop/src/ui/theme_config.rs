use super::*;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ThemeOverrides {
    colors: ColorOverrides,
    spacing: SpacingOverrides,
    radii: RadiusOverrides,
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

impl Theme {
    /// Load the optional user theme over the built-in defaults. Invalid files
    /// are ignored as a whole so partial parsing cannot leave a mixed theme.
    pub fn load_user() -> Self {
        let Some(path) = theme_config_path() else {
            return Self::default();
        };
        let source = match fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(error) => {
                eprintln!("Could not read theme config {}: {error}", path.display());
                return Self::default();
            }
        };
        let result = toml::from_str::<ThemeOverrides>(&source)
            .map_err(|error| error.to_string())
            .and_then(Theme::try_from);
        match result {
            Ok(theme) => theme,
            Err(error) => {
                eprintln!("Ignoring invalid theme config {}: {error}", path.display());
                Self::default()
            }
        }
    }
}

impl TryFrom<ThemeOverrides> for Theme {
    type Error = String;

    fn try_from(overrides: ThemeOverrides) -> Result<Self, Self::Error> {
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

        metric(
            &mut theme.spacing.control_height,
            overrides.spacing.control_height,
            "spacing.control_height",
            24.0,
            80.0,
        )?;
        metric(
            &mut theme.spacing.control_horizontal,
            overrides.spacing.control_horizontal,
            "spacing.control_horizontal",
            0.0,
            48.0,
        )?;
        metric(
            &mut theme.spacing.panel_padding,
            overrides.spacing.panel_padding,
            "spacing.panel_padding",
            0.0,
            64.0,
        )?;
        metric(
            &mut theme.spacing.field_padding,
            overrides.spacing.field_padding,
            "spacing.field_padding",
            0.0,
            32.0,
        )?;
        metric(
            &mut theme.spacing.chrome_height,
            overrides.spacing.chrome_height,
            "spacing.chrome_height",
            24.0,
            120.0,
        )?;
        metric(
            &mut theme.spacing.content_horizontal,
            overrides.spacing.content_horizontal,
            "spacing.content_horizontal",
            0.0,
            96.0,
        )?;
        metric(
            &mut theme.spacing.content_vertical,
            overrides.spacing.content_vertical,
            "spacing.content_vertical",
            0.0,
            96.0,
        )?;
        metric(
            &mut theme.spacing.composer_horizontal,
            overrides.spacing.composer_horizontal,
            "spacing.composer_horizontal",
            0.0,
            96.0,
        )?;
        metric(
            &mut theme.spacing.composer_vertical,
            overrides.spacing.composer_vertical,
            "spacing.composer_vertical",
            0.0,
            96.0,
        )?;
        metric(
            &mut theme.spacing.footer_horizontal,
            overrides.spacing.footer_horizontal,
            "spacing.footer_horizontal",
            0.0,
            96.0,
        )?;
        metric(
            &mut theme.spacing.section_gap,
            overrides.spacing.section_gap,
            "spacing.section_gap",
            0.0,
            48.0,
        )?;
        metric(
            &mut theme.radii.control,
            overrides.radii.control,
            "radii.control",
            0.0,
            32.0,
        )?;
        metric(
            &mut theme.radii.panel,
            overrides.radii.panel,
            "radii.panel",
            0.0,
            32.0,
        )?;
        metric(
            &mut theme.radii.field,
            overrides.radii.field,
            "radii.field",
            0.0,
            32.0,
        )?;
        Ok(theme)
    }
}

fn parse_color(name: &str, value: &str) -> Result<u32, String> {
    let digits = value.strip_prefix('#').unwrap_or(value);
    let expected_len = if name == "selection" { 8 } else { 6 };
    if digits.len() != expected_len || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        let format = if expected_len == 8 {
            "#RRGGBBAA"
        } else {
            "#RRGGBB"
        };
        return Err(format!("colors.{name} must be {format}"));
    }
    u32::from_str_radix(digits, 16)
        .map_err(|_| format!("colors.{name} is not a valid hexadecimal color"))
}

fn metric(
    target: &mut f32,
    value: Option<f32>,
    name: &str,
    min: f32,
    max: f32,
) -> Result<(), String> {
    if let Some(value) = value {
        if !value.is_finite() || !(min..=max).contains(&value) {
            return Err(format!("{name} must be between {min} and {max}"));
        }
        *target = value;
    }
    Ok(())
}

fn theme_config_path() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|directory| directory.join("gpui-pass").join("theme.toml"))
}
