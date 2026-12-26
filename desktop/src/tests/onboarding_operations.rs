use super::*;
use std::{fs, os::unix::fs::PermissionsExt};

const FAKE_GPG: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/onboarding-gpg.sh"
);

#[gpui::test]
fn interrupted_setup_releases_the_form_without_losing_recipients(cx: &mut gpui::TestAppContext) {
    let options = Options {
        store: None,
        gpg: FAKE_GPG.into(),
        demo: false,
        loading_demo: false,
        onboarding_demo: true,
    };
    let window = cx.add_window(|window, cx| PassApp::new(options, window, cx));
    window
        .update(cx, |app, _, cx| {
            let (sender, receiver) = mpsc::sync_channel(1);
            app.state.custom_entry_name = "alice@example.com".into();
            app.state.onboarding.as_mut().unwrap().pending = Some(receiver);
            app.poll_onboarding(cx);
            assert!(app.state.onboarding.as_ref().unwrap().pending.is_some());
            drop(sender);
            app.poll_onboarding(cx);
            assert!(app.state.onboarding.as_ref().unwrap().pending.is_none());
            assert_eq!(app.state.custom_entry_name, "alice@example.com");
            let notice = app.state.notification.as_ref().unwrap();
            assert!(notice.kind == NotificationKind::Error);
            assert_eq!(
                notice.message,
                i18n::label("error-initialization-interrupted")
            );
        })
        .unwrap();
}

#[gpui::test]
fn discovery_respects_edits_and_setup_restarts(cx: &mut gpui::TestAppContext) {
    let options = Options {
        store: None,
        gpg: FAKE_GPG.into(),
        demo: false,
        loading_demo: false,
        onboarding_demo: true,
    };
    let window = cx.add_window(|window, cx| PassApp::new(options, window, cx));
    let root = tempfile::tempdir().unwrap();
    for input in [None, Some("manual@example.com")] {
        window
            .update(cx, |app, _, cx| {
                app.state.onboarding_demo = false;
                app.open_onboarding(root.path().into(), false, cx);
                if let Some(text) = input {
                    app.replace_custom_entry_name(None, text, cx);
                }
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |app, _, _| {
                assert_eq!(
                    app.state.custom_entry_name,
                    input.unwrap_or("alice@example.com")
                );
                let setup = app.state.onboarding.as_ref().unwrap();
                assert!(setup.recipient_pending.is_none());
            })
            .unwrap();
    }
    window
        .update(cx, |app, _, cx| {
            app.open_onboarding(root.path().into(), false, cx);
            let setup = app.state.onboarding.as_ref().unwrap();
            let cancel = setup
                .recipient_pending
                .as_ref()
                .unwrap()
                .cancellation
                .clone();
            app.open_onboarding(root.path().into(), true, cx);
            assert!(cancel.is_cancelled());
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |app, _, _| {
            assert_eq!(app.state.custom_entry_name, constants::DEMO_RECIPIENT);
        })
        .unwrap();
}

#[test]
fn signed_initialization_writes_policy_and_preserves_non_empty_targets() {
    let root = tempfile::tempdir().unwrap();
    let executable = Path::new(FAKE_GPG);
    let recipients = vec!["alice@example.com".to_owned()];
    let signing_keys = vec!["TEST-FINGERPRINT".to_owned()];
    let store = root.path().join("store");

    initialize_store(&store, executable, &recipients, &signing_keys).unwrap();

    assert_eq!(
        fs::read(store.join(".gpg-id")).unwrap(),
        b"alice@example.com\n"
    );
    assert_eq!(fs::read(store.join(".gpg-id.sig")).unwrap(), b"signature");
    assert_eq!(
        fs::metadata(&store).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(store.join(".gpg-id"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    let non_empty = root.path().join("non-empty");
    fs::create_dir(&non_empty).unwrap();
    fs::write(non_empty.join("KEEP.txt"), b"preserve").unwrap();
    assert!(matches!(
        initialize_store(&non_empty, executable, &recipients, &signing_keys),
        Err(Error::StoreNotEmpty)
    ));
    assert_eq!(fs::read(non_empty.join("KEEP.txt")).unwrap(), b"preserve");
    assert!(!non_empty.join(".gpg-id").exists());
}

#[test]
fn failed_signature_does_not_create_a_store() {
    let root = tempfile::tempdir().unwrap();
    let store = root.path().join("store");
    let recipients = vec!["alice@example.com".to_owned()];
    let signing_keys = vec!["MISSING-FINGERPRINT".to_owned()];

    let error =
        initialize_store(&store, Path::new(FAKE_GPG), &recipients, &signing_keys).unwrap_err();
    assert!(matches!(error, Error::SigningFailed), "{error:?}");
    assert!(!store.exists());
}
