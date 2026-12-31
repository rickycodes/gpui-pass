use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
use gpui::SharedString;
use std::{borrow::Cow, sync::OnceLock};
use unic_langid::LanguageIdentifier;

const EN_US: &str = include_str!("../../../locales/en-US/main.ftl");

struct Localization {
    bundle: FluentBundle<FluentResource>,
}

impl Localization {
    fn english() -> Self {
        let language: LanguageIdentifier = "en-US".parse().expect("valid built-in locale");
        let mut bundle = FluentBundle::new_concurrent(vec![language]);
        let resource = FluentResource::try_new(EN_US.to_owned())
            .unwrap_or_else(|(_, error)| panic!("invalid built-in Fluent catalog: {error:?}"));
        bundle
            .add_resource(resource)
            .expect("built-in Fluent catalog has no duplicate messages");
        Self { bundle }
    }

    fn text(&self, id: &str) -> String {
        self.format(id, None).into_owned()
    }

    fn format(&self, id: &str, args: Option<&FluentArgs<'_>>) -> Cow<'_, str> {
        let Some(pattern) = self
            .bundle
            .get_message(id)
            .and_then(|message| message.value())
        else {
            #[cfg(test)]
            panic!("missing Fluent message: {id}");
            #[cfg(not(test))]
            return Cow::Owned(id.to_owned());
        };
        let mut errors = Vec::new();
        let value = self.bundle.format_pattern(pattern, args, &mut errors);
        #[cfg(test)]
        assert!(errors.is_empty(), "could not format Fluent message: {id}");
        value
    }
}

static LOCALIZATION: OnceLock<Localization> = OnceLock::new();

// Fluent borrows plain labels from the process-lifetime catalog. Formatted
// messages can still be owned; never retain their arguments in a cache.
pub fn label(id: &str) -> SharedString {
    match LOCALIZATION
        .get_or_init(Localization::english)
        .format(id, None)
    {
        Cow::Borrowed(value) => SharedString::new_static(value),
        Cow::Owned(value) => value.into(),
    }
}

pub fn text(id: &str) -> String {
    LOCALIZATION.get_or_init(Localization::english).text(id)
}

pub fn text_with_args(id: &str, args: &FluentArgs<'_>) -> String {
    LOCALIZATION
        .get_or_init(Localization::english)
        .format(id, Some(args))
        .into_owned()
}
pub(crate) fn core_error_id(error: &gpui_pass_core::Error) -> &'static str {
    use gpui_pass_core::Error;

    match error {
        Error::Io(_) => "error-store-access",
        Error::InvalidEntry => "error-invalid-entry",
        Error::StoreTooLarge => "error-store-too-large",
        Error::UnsupportedPlatform => "error-unsupported-platform",
        Error::InvalidExecutable => "error-invalid-gpg-executable",
        Error::DecryptionFailed => "error-decryption-failed",
        Error::MissingSecretKey => "error-missing-secret-key",
        Error::CardNotReady => "error-card-not-ready",
        Error::Cancelled => "error-cancelled",
        Error::TimedOut => "error-operation-timed-out",
        Error::SecretTooLarge => "error-secret-too-large",
        Error::InvalidText => "error-invalid-entry-text",
        Error::InvalidGenerationLength => "error-invalid-generation-length",
        Error::RandomUnavailable => "error-random-unavailable",
        Error::InvalidWordList => "error-invalid-word-list",
        Error::MissingRecipients => "error-missing-recipients",
        Error::InvalidRecipients => "error-invalid-recipients",
        Error::RecipientUnavailable => "error-recipient-unavailable",
        Error::InvalidSigningKey => "error-invalid-signing-key",
        Error::UnsafeLockDirectory => "error-unsafe-lock-directory",
        Error::RecipientSignatureRequired => "error-recipient-signature-required",
        Error::UnsignedRecipients => "error-unsigned-recipients",
        Error::InvalidRecipientSignature => "error-invalid-recipient-signature",
        Error::RecipientPolicyChanged => "error-recipient-policy-changed",
        Error::MoveIncomplete => "move-entry-incomplete",
        Error::DeletionNotSynced => "error-deletion-not-synced",
        Error::EntryAlreadyExists => "error-entry-already-exists",
        Error::EntryNotFound => "error-entry-not-found",
        Error::EntryConflict => "error-entry-conflict",
        Error::EncryptionFailed => "error-encryption-failed",
        Error::SigningFailed => "error-signing-failed",
        Error::StoreNotEmpty => "error-store-not-empty",
        Error::StoreAlreadyInitialized => "error-store-already-initialized",
        Error::MissingHome => "error-store-path-required",
    }
}

pub fn core_error(error: &gpui_pass_core::Error) -> String {
    text(core_error_id(error))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: Cow<'_, str>) -> String {
        text.chars()
            .filter(|character| !matches!(character, '\u{2068}' | '\u{2069}'))
            .collect()
    }

    #[test]
    fn recipient_picker_uses_singular_and_plural_key_counts() {
        let localization = Localization::english();
        for (count, expected) in [(1, "Choose from 1 GPG key"), (2, "Choose from 2 GPG keys")] {
            let mut args = FluentArgs::new();
            args.set("count", count);
            assert_eq!(
                plain(localization.format("gpg-recipient-choices", Some(&args))),
                expected
            );
        }
    }

    #[test]
    fn clipboard_countdown_formats_the_number_and_plural() {
        let localization = Localization::english();

        let mut one = FluentArgs::new();
        one.set("seconds", 1_i64);
        assert_eq!(
            plain(localization.format("clipboard-restores-in", Some(&one))),
            "Clipboard restores in 1 second"
        );

        let mut several = FluentArgs::new();
        several.set("seconds", 12_i64);
        assert_eq!(
            plain(localization.format("clipboard-restores-in", Some(&several))),
            "Clipboard restores in 12 seconds"
        );
    }
    #[test]
    fn memorable_word_labels_use_singular_and_plural_forms() {
        let localization = Localization::english();
        let mut one = FluentArgs::new();
        one.set("count", 1_i64);
        assert!(plain(localization.format("memorable-word-count", Some(&one))).contains("1 WORD"));

        let mut several = FluentArgs::new();
        several.set("count", 4_i64);
        assert!(
            plain(localization.format("memorable-word-count", Some(&several))).contains("4 WORDS")
        );

        let mut summary = FluentArgs::new();
        summary.set("words", 4_i64);
        summary.set("bits", "96");
        let summary = plain(localization.format("memorable-strength-summary", Some(&summary)));
        assert!(summary.contains("4 WORDS"));
        assert!(summary.contains("96 BITS"));
    }

    #[test]
    fn core_errors_and_remaining_ui_messages_resolve_from_catalog() {
        use gpui_pass_core::Error;

        let errors = [
            Error::Io(std::io::Error::other("test")),
            Error::InvalidEntry,
            Error::StoreTooLarge,
            Error::UnsupportedPlatform,
            Error::InvalidExecutable,
            Error::DecryptionFailed,
            Error::MissingSecretKey,
            Error::CardNotReady,
            Error::Cancelled,
            Error::TimedOut,
            Error::SecretTooLarge,
            Error::InvalidText,
            Error::InvalidGenerationLength,
            Error::RandomUnavailable,
            Error::InvalidWordList,
            Error::MissingRecipients,
            Error::InvalidRecipients,
            Error::RecipientUnavailable,
            Error::InvalidSigningKey,
            Error::UnsafeLockDirectory,
            Error::RecipientSignatureRequired,
            Error::UnsignedRecipients,
            Error::InvalidRecipientSignature,
            Error::RecipientPolicyChanged,
            Error::MoveIncomplete,
            Error::DeletionNotSynced,
            Error::EntryAlreadyExists,
            Error::EntryNotFound,
            Error::EntryConflict,
            Error::EncryptionFailed,
            Error::SigningFailed,
            Error::StoreNotEmpty,
            Error::StoreAlreadyInitialized,
            Error::MissingHome,
        ];
        let localization = Localization::english();
        for error in errors {
            let id = core_error_id(&error);
            assert_ne!(localization.text(id), id, "missing Fluent message: {id}");
        }

        for id in [
            "status-generating-and-encrypting-entry",
            "status-pass-generates-before-encryption",
            "status-encrypting-new-entry",
            "status-text-stays-in-memory-until-encryption",
            "status-preparing-entry-update",
            "status-updated-content-stays-in-memory-until-encryption",
            "status-copying-entry",
            "status-follow-prompt-for-copy",
            "status-preparing-entry-move",
            "status-original-stays-until-destination-ready",
            "status-unlocking-entry",
            "status-entry-hidden-during-unlock",
            "status-continue-security-key",
            "status-finish-system-prompt-and-touch",
            "status-complete-system-prompt",
            "status-follow-prompt-to-unlock",
            "status-check-security-key",
            "status-refreshing-readers",
            "status-security-key-busy",
            "status-connect-security-key",
            "status-insert-smartcard-follow-prompt",
            "status-waiting-for-operation",
            "status-another-app-using-security-key",
            "status-decrypting-entry",
            "status-entry-hidden-until-integrity-checks",
            "status-write-only-after-gnupg-success",
            "smartcard-unknown-application",
            "smartcard-generic-application",
            "smartcard-key-label",
            "smartcard-key-purpose",
            "smartcard-key-purpose-signing",
            "smartcard-key-purpose-encryption",
            "smartcard-key-purpose-authentication",
            "smartcard-unknown-key-algorithm",
            "smartcard-usb-location-value",
            "gpg-key-label",
            "onboarding-demo-key",
            "memorable-word-count",
            "memorable-strength-summary",
        ] {
            assert!(
                localization
                    .bundle
                    .get_message(id)
                    .and_then(|message| message.value())
                    .is_some(),
                "missing Fluent message: {id}"
            );
        }
    }
}
