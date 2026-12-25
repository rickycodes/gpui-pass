use super::*;
use crate::app_state::{OnboardingState, RecipientDiscovery};
use std::path::Path;

fn initialize_store(
    path: &Path,
    executable: &Path,
    recipients: &[String],
    signing_keys: &[String],
) -> Result<(), Error> {
    Store::initialize(path, recipients, |contents| {
        let gpg = Gpg::new(executable)?;
        gpg.validate_recipients(recipients)?;
        if signing_keys.is_empty() {
            Ok(None)
        } else {
            gpg.sign_detached(contents, signing_keys).map(Some)
        }
    })
    .map(|_| ())
}

impl PassApp {
    pub(super) fn open_onboarding(&mut self, path: PathBuf, preview: bool, cx: &mut Context<Self>) {
        self.clear_create_entry();
        let mut onboarding = OnboardingState::new(path, preview);
        if preview {
            if self.state.onboarding_demo {
                onboarding.recipient_choices = (1..=10)
                    .map(|index| {
                        let email = format!("key{index}@example.invalid");
                        let mut args = FluentArgs::new();
                        args.set("index", index as i64);
                        args.set("email", email.as_str());
                        recipient_suggestion::RecipientChoice {
                            label: i18n::text_with_args("onboarding-demo-key", &args),
                            email: Some(email),
                            fingerprint: format!("{index:040X}"),
                        }
                    })
                    .collect();
            } else {
                self.state.custom_entry_name = constants::DEMO_RECIPIENT.into();
                let len = self.state.custom_entry_name.len();
                self.state.custom_entry_name_input.move_to_end(len);
            }
        } else {
            let executable = self.state.gpg.clone();
            let cancellation = Cancellation::default();
            let cancel = cancellation.clone();
            let scan = cx.background_spawn(async move {
                recipient_suggestion::discover_recipients(&executable, &cancel)
            });
            let task = cx.spawn(async move |entity, cx| {
                let choices = scan.fallible().await.unwrap_or_default();
                let _ = entity.update(cx, |app, cx| app.apply_recipient_choices(choices, cx));
            });
            onboarding.recipient_pending = Some(RecipientDiscovery {
                cancellation,
                _task: task,
            });
        }
        self.state.onboarding = Some(onboarding);
        self.clear_message();
        cx.notify();
    }

    fn apply_recipient_choices(
        &mut self,
        choices: Vec<recipient_suggestion::RecipientChoice>,
        cx: &mut Context<Self>,
    ) {
        let Some(onboarding) = self.state.onboarding.as_mut() else {
            return;
        };
        onboarding.recipient_pending = None;
        if choices.is_empty() {
            return;
        }
        if let Some(email) = recipient_suggestion::single_email_suggestion(&choices) {
            if !onboarding.recipient_edited {
                self.replace_custom_entry_name(None, email, cx);
            }
        } else {
            onboarding.recipient_choices = choices;
            cx.notify();
        }
    }

    pub(super) fn select_onboarding_recipient(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(fingerprint) = self
            .state
            .onboarding
            .as_ref()
            .filter(|onboarding| onboarding.pending.is_none())
            .and_then(|onboarding| onboarding.recipient_choices.get(index))
            .map(|choice| choice.fingerprint.clone())
        else {
            return;
        };
        if let Some(onboarding) = self.state.onboarding.as_mut() {
            onboarding.recipient_picker_open = false;
        }
        self.replace_custom_entry_name(None, &fingerprint, cx);
    }

    pub(super) fn finish_onboarding_preview(&mut self, cx: &mut Context<Self>) {
        self.state.onboarding = None;
        self.state.onboarding_demo = false;
        self.state.demo = true;
        self.state.demo_empty_store = true;
        self.state.path = None;
        self.clear_create_entry();
        self.refresh(cx);
    }

    pub(super) fn initialize_onboarding(&mut self, cx: &mut Context<Self>) {
        if self.state.store_picker_open
            || self
                .state
                .onboarding
                .as_ref()
                .is_none_or(|onboarding| onboarding.pending.is_some())
        {
            return;
        }
        let Some(onboarding) = self.state.onboarding.as_ref() else {
            return;
        };
        let preview = onboarding.preview;
        let path = onboarding.path.clone();
        let recipients: Vec<_> = self
            .state
            .custom_entry_name
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        if recipients.is_empty() {
            return self.show_error(i18n::text("gpg-recipient-required"), cx);
        }
        if preview {
            self.finish_onboarding_preview(cx);
            return;
        }
        if let Some(onboarding) = self.state.onboarding.as_mut() {
            onboarding.recipient_pending = None;
            onboarding.recipient_choices.clear();
        }
        let executable = self.state.gpg.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = (|| {
                let signing_keys = configured_signing_keys()?;
                initialize_store(&path, &executable, &recipients, &signing_keys)
            })();
            let _ = sender.send(result);
        });
        self.clear_message();
        self.state
            .onboarding
            .as_mut()
            .expect("onboarding remains active")
            .pending = Some(receiver);
        cx.notify();
    }

    pub(super) fn poll_onboarding(&mut self, cx: &mut Context<Self>) {
        let Some(result) = self.state.onboarding.as_mut().and_then(|onboarding| {
            let result = onboarding.pending.as_ref()?.try_recv().ok()?;
            onboarding.pending = None;
            Some(result)
        }) else {
            return;
        };
        match result {
            Ok(()) => {
                let path = self
                    .state
                    .onboarding
                    .take()
                    .map(|onboarding| onboarding.path);
                self.state.custom_entry_name.clear();
                self.state.custom_entry_name_input.reset();
                self.state.path = path.clone();
                self.refresh(cx);
                if let Some(path) = path {
                    self.persist_store_path(&path, "initialized-store-location-save-failed");
                }
            }
            Err(error) => self.set_error(i18n::core_error(&error)),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    const FAKE_GPG: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/onboarding-gpg.sh"
    );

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
}
