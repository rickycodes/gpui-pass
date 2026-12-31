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
        let Some(onboarding) = self.state.onboarding.as_mut() else {
            return;
        };
        if onboarding.pending.is_some() {
            return;
        }
        let Some(choice) = onboarding.recipient_choices.get(index) else {
            return;
        };
        let fingerprint = choice.fingerprint.clone();
        onboarding.recipient_picker_open = false;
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
        let Some(onboarding) = self.state.onboarding.as_mut() else {
            return;
        };
        if self.state.store_picker.is_some() || onboarding.pending.is_some() {
            return;
        }
        let mut recipients = self.state.custom_entry_name.split_whitespace().peekable();
        if recipients.peek().is_none() {
            return self.show_error(i18n::text("gpg-recipient-required"), cx);
        }
        if onboarding.preview {
            return self.finish_onboarding_preview(cx);
        }

        let recipients: Vec<_> = recipients.map(str::to_owned).collect();
        let path = onboarding.path.clone();
        let executable = self.state.gpg.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        onboarding.recipient_pending = None;
        onboarding.recipient_choices.clear();
        onboarding.pending = Some(receiver);
        let operation = self.start_operation("initialize");
        std::thread::spawn(move || {
            let result = (|| {
                let signing_keys = configured_signing_keys()?;
                initialize_store(&path, &executable, &recipients, &signing_keys)
            })();
            let _ = sender.send(operation.finish(result, None));
        });
        self.clear_message();
        cx.notify();
    }

    pub(super) fn poll_onboarding(&mut self, cx: &mut Context<Self>) {
        let Some(onboarding) = self.state.onboarding.as_mut() else {
            return;
        };
        let Some(pending) = &onboarding.pending else {
            return;
        };
        let result = match pending.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
            Ok(result) => Some(result),
        };
        onboarding.pending = None;
        match result {
            Some(Ok(())) => {
                let path = std::mem::take(&mut onboarding.path);
                self.state.onboarding = None;
                self.state.custom_entry_name.clear();
                self.state.custom_entry_name_input.reset();
                self.state.path = Some(path.clone());
                self.refresh(cx);
                self.persist_store_path(&path, "initialized-store-location-save-failed");
            }
            Some(Err(error)) => self.set_error(i18n::core_error(&error)),
            None => self.set_error(i18n::text("error-initialization-interrupted")),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    include!("../tests/onboarding_operations.rs");
}
