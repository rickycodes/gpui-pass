use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ComposerMode {
    #[default]
    PassDefault,
    New,
    Memorable,
}

pub(super) const CREATE_CONTENT_HEIGHT: f32 = 100.;
pub(super) const CREATE_OPTIONS_HEIGHT: f32 = 80.;
pub(super) const CREATE_CONTENT_LABEL_HEIGHT: f32 = 16.;
pub(super) const CREATE_PANEL_MIN_HEIGHT: f32 = 560.;

pub(super) struct OverwriteConfirmation {
    pub(super) entry: Entry,
    pub(super) revision: EntryRevision,
}

// The launch environment is fixed for this process. Don't reparse the
// alphabet or reformat the hint on each keystroke.
pub(super) static PASS_DEFAULT_HINT: LazyLock<SharedString> = LazyLock::new(|| {
    let Ok(defaults) = gpui_pass_core::PassDefaults::from_env() else {
        return i18n::text("pass-default-invalid").into();
    };
    let alphabet = defaults.alphabet();
    let mut args = FluentArgs::new();
    args.set("length", defaults.length as i64);
    args.set("pool", alphabet.len() as i64);
    let mut classes = Vec::new();
    for (id, matches) in [
        ("pass-uppercase", u8::is_ascii_uppercase as fn(&u8) -> bool),
        ("pass-lowercase", u8::is_ascii_lowercase),
        ("pass-digits", u8::is_ascii_digit),
        ("pass-symbols", u8::is_ascii_punctuation),
    ] {
        if alphabet.iter().any(matches) {
            classes.push(i18n::text(id));
        }
    }
    args.set("classes", classes.join(", "));
    i18n::text_with_args("pass-default-help", &args).into()
});
