use super::*;

fn demo_secret() -> Result<Secret, Error> {
    Secret::from_bytes(Zeroizing::new(constants::DEMO_SECRET.as_bytes().to_vec()))
}

// A disconnected worker must not leave the session or card probes busy forever.
fn poll_decryption<T>(receiver: &Receiver<Result<T, Error>>) -> Option<Result<T, Error>> {
    match receiver.try_recv() {
        Ok(result) => Some(result),
        Err(mpsc::TryRecvError::Empty) => None,
        Err(mpsc::TryRecvError::Disconnected) => Some(Err(Error::DecryptionFailed)),
    }
}

impl PassApp {
    pub(super) fn visible_entry(&self, now: Instant) -> Option<&str> {
        if self.state.entry_edit.editing {
            self.state.session.reveal_deadline(&now)?;
            Some(self.state.composer_content.as_str())
        } else {
            self.state.session.revealed(now).map(Secret::expose)
        }
    }

    pub(super) fn reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.focus.focus(window, cx);
        if self.state.saving.is_some()
            || self.state.copy_pending.is_some()
            || self.state.device_verification.running()
            || self.state.session.is_pending()
            || !window.is_window_active()
        {
            return;
        }
        if self.state.entry_edit.editing || self.state.session.revealed(Instant::now()).is_some() {
            self.hide(cx);
            return;
        }
        self.state.revealed_revision = None;
        let Some(request) = self.state.session.begin_reveal() else {
            return;
        };
        self.clear_message();
        let (sender, receiver) = mpsc::sync_channel(1);
        if self.state.demo {
            let _ = sender.send(demo_secret().map(|secret| (secret, None)));
        } else {
            let Some(store) = self.state.store.clone() else {
                self.state.session.fail_reveal(&request);
                self.clear_qr();
                return;
            };
            let kind = if matches!(self.state.qr, QrState::PreparingEntry) {
                "qr"
            } else {
                "reveal"
            };
            let Some((gpg, operation)) = self.operation_gpg(kind, cx) else {
                self.state.session.fail_reveal(&request);
                self.clear_qr();
                return;
            };
            let entry = request.entry.clone();
            let cancel = request.cancellation.clone();
            let progress = request.progress.clone();
            std::thread::spawn(move || {
                let result = gpg
                    .decrypt_with_revision(&store, &entry, &cancel, &progress)
                    .map(|(secret, revision)| (secret, Some(revision)));
                let _ = sender.send(operation.finish(result, Some(&progress)));
            });
        }
        self.state.reveal = Some((request, receiver));
        cx.notify();
    }

    pub(super) fn show_entry_qr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.session.selected().is_none() || self.state.saving.is_some() {
            return;
        }
        self.state.keyboard.remember(window, cx);
        let now = Instant::now();
        if let Some(text) = self.visible_entry(now) {
            let image = QrCodeImage::for_entry(text);
            if !self.state.entry_edit.dirty {
                self.clear_edit();
            }
            self.display_entry_qr(image, self.state.revealed_revision);
            self.state.focus.focus(window, cx);
            cx.notify();
            return;
        }

        if self.state.entry_edit.editing {
            return self.cancel_edit(cx);
        }
        self.state.qr = QrState::PreparingEntry;
        cx.notify();
        self.reveal(window, cx);
        if self.state.reveal.is_none() && !self.state.session.is_pending() {
            self.clear_qr();
            cx.notify();
        }
    }

    pub(super) fn copy_selected(&mut self, cx: &mut Context<Self>) {
        if self.state.foreground_card_active() || self.state.saving.is_some() {
            return;
        }
        let Some(entry) = self.state.session.selected().cloned() else {
            return;
        };
        self.clear_message();
        if let Some(text) = self.visible_entry(Instant::now()) {
            self.copy_to_clipboard(text.to_owned(), entry.name().to_owned(), cx);
            return;
        }
        if self.state.entry_edit.editing {
            return self.cancel_edit(cx);
        }
        let status =
            OperationStatus::working("status-copying-entry", "status-follow-prompt-for-copy");
        let worker = if self.state.demo {
            let (sender, receiver) = mpsc::sync_channel(1);
            let _ = sender.send(demo_secret());
            Worker {
                receiver,
                progress: OperationProgress::new(status),
                cancellation: Cancellation::default(),
            }
        } else {
            let Some(store) = self.state.store.clone() else {
                return self.show_error(i18n::text("copy-entry-store-required"), cx);
            };
            let Some((gpg, operation)) = self.operation_gpg("copy", cx) else {
                return;
            };
            let worker_entry = entry.clone();
            Worker::start(status, move |cancel, progress| {
                let result = gpg.decrypt_with_progress(&store, &worker_entry, cancel, progress);
                operation.finish(result, Some(progress))
            })
        };
        self.state.copy_pending = Some(PendingCopy { entry, worker });
        cx.notify();
    }

    pub(super) fn poll_reveal(&mut self, cx: &mut Context<Self>) {
        // Leave QR decrypt results queued while GPG pinentry owns focus.
        let preparing_qr = matches!(self.state.qr, QrState::PreparingEntry);
        if !self.state.active && preparing_qr {
            return;
        }
        let Some(result) = self
            .state
            .reveal
            .as_ref()
            .and_then(|(_, rx)| poll_decryption(rx))
        else {
            return;
        };
        let (request, _) = self.state.reveal.take().expect("request available");
        match result {
            Ok((secret, revision)) => {
                if preparing_qr && self.state.session.selected() == Some(&request.entry) {
                    self.display_entry_qr(QrCodeImage::for_entry(secret.expose()), revision);
                } else if !self.state.session.finish_reveal(
                    &request,
                    secret,
                    self.state.active,
                    Instant::now(),
                ) {
                    self.set_error(i18n::text("entry-stayed-hidden"));
                    self.clear_qr();
                } else {
                    self.state.revealed_revision = revision;
                }
            }
            Err(error) => {
                if self.state.session.fail_reveal(&request) {
                    self.clear_qr();
                    self.set_error(i18n::core_error(&error));
                }
            }
        }
        cx.notify();
    }

    pub(super) fn poll_copy(&mut self, cx: &mut Context<Self>) {
        let Some(result) = self
            .state
            .copy_pending
            .as_ref()
            .and_then(|copy| poll_decryption(&copy.worker.receiver))
        else {
            return;
        };
        let pending = self
            .state
            .copy_pending
            .take()
            .expect("copy request available");
        let entry = &pending.entry;
        if self.state.active && self.state.session.selected() == Some(entry) {
            match result {
                Ok(secret) => {
                    self.copy_to_clipboard(secret.expose().to_owned(), entry.name().to_owned(), cx);
                }
                Err(error) => self.set_error(i18n::core_error(&error)),
            }
        }
        cx.notify();
    }

    pub(super) fn copy_to_clipboard(
        &mut self,
        content: String,
        source: String,
        cx: &mut Context<Self>,
    ) {
        self.clear_qr();
        let timeout = std::env::var("PASSWORD_STORE_CLIP_TIME").ok();
        let deadline =
            clipboard::clipboard_deadline(cx.background_executor().now(), timeout.as_deref());
        let item = self
            .state
            .clipboard
            .copy(content, source, cx.read_from_clipboard(), deadline);
        cx.write_to_clipboard(item);
        self.state.clipboard_seconds = None;
        cx.notify();
    }

    pub(super) fn restore_pass_clipboard(&mut self, cx: &mut App) {
        self.clear_qr();
        if let Some(item) = self.state.clipboard.restore(cx.read_from_clipboard()) {
            cx.write_to_clipboard(item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_a_copy_request_cancels_its_worker() {
        let worker = Worker::start(
            OperationStatus::working("status-copying-entry", "status-follow-prompt-for-copy"),
            |_, _| demo_secret(),
        );
        let cancellation = worker.cancellation.clone();
        let pending = PendingCopy {
            entry: Entry::from_relative_file("test.gpg").unwrap(),
            worker,
        };
        drop(pending);
        assert!(cancellation.is_cancelled());
    }
}
