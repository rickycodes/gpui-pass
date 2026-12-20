use super::*;

impl PassApp {
    pub(super) fn can_transfer_entry(&self) -> bool {
        !self.state.demo
            && self.state.store.is_some()
            && self.state.saving.is_none()
            && self.state.pending_confirmation.is_none()
            && self.state.move_dialog.is_none()
            && !self.state.entry_edit.editing
            && !self.state.session.is_pending()
            && self.state.copy_pending.is_none()
    }

    pub(super) fn request_transfer(
        &mut self,
        kind: EntryTransfer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_transfer_entry() {
            return;
        }
        let Some(source) = self.state.session.selected().cloned() else {
            return;
        };
        self.clear_qr();
        self.state.session.hide();
        self.state.reveal = None;
        self.state.revealed_revision = None;
        self.state.custom_entry_name = source.name().to_owned();
        self.state
            .custom_entry_name_input
            .select_all(self.state.custom_entry_name.len());
        self.state.move_dialog = Some(MoveDialogState::new(
            kind,
            source,
            folder_choices(&self.state.entries),
        ));
        self.state.keyboard.remember(window, cx);
        self.state.focus.focus(window);
        self.clear_message();
        cx.notify();
    }

    pub(super) fn select_move_folder(&mut self, folder: String, cx: &mut Context<Self>) {
        let Some(dialog) = self.state.move_dialog.as_ref() else {
            return;
        };
        if dialog.pending.is_some() || !dialog.folders.contains(&folder) {
            return;
        }
        let name = self
            .state
            .custom_entry_name
            .trim()
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| dialog.source.title());
        self.state.custom_entry_name = if folder.is_empty() {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        };
        self.state
            .custom_entry_name_input
            .move_to_end(self.state.custom_entry_name.len());
        self.clear_message();
        cx.notify();
    }

    pub(super) fn confirm_move_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = &self.state.move_dialog else {
            return;
        };
        if dialog.pending.is_some() {
            return;
        }
        let Ok(destination) =
            dialog.destination(&self.state.custom_entry_name, &self.state.entries)
        else {
            return;
        };
        let source = dialog.source.clone();
        let kind = dialog.kind;
        self.state.focus.focus(window);
        let Some(store) = self.state.store.clone() else {
            self.set_error(i18n::text("edit-entry-store-required"));
            cx.notify();
            return;
        };
        let gpg = match Gpg::new(&self.state.gpg) {
            Ok(gpg) => gpg,
            Err(error) => {
                self.set_error(i18n::core_error(&error));
                cx.notify();
                return;
            }
        };
        self.invalidate_store_change_scan();
        let status = match kind {
            EntryTransfer::Move => OperationStatus::working(
                "status-preparing-entry-move",
                "status-original-stays-until-destination-ready",
            ),
            EntryTransfer::Duplicate => OperationStatus::working(
                "status-preparing-entry-duplicate",
                "status-original-unchanged",
            ),
        };
        let pending = PendingMove {
            destination: destination.clone(),
            worker: Worker::start(status, move |cancel, progress| {
                gpg.transfer_entry(kind, &store, &source, &destination, cancel, progress)
            }),
        };
        if let Some(dialog) = &mut self.state.move_dialog {
            dialog.pending = Some(pending);
        }
        self.clear_message();
        cx.notify();
    }

    fn close_move_dialog(&mut self) {
        self.state.move_dialog = None;
        self.state.custom_entry_name.zeroize();
        self.state.custom_entry_name_input.reset();
    }

    pub(super) fn cancel_move_entry(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = self.state.pending_move() {
            // The worker may already have published the destination. Keep polling.
            pending.worker.cancellation.cancel();
        } else if self.state.move_dialog.is_some() {
            self.close_move_dialog();
        } else {
            return;
        }
        cx.notify();
    }

    pub(super) fn poll_move_entry(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.state.pending_move() else {
            return;
        };
        let result = match pending.worker.receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(Error::MoveIncomplete),
        };
        self.finish_transfer(result, cx);
    }

    pub(super) fn finish_transfer(&mut self, result: MoveResult, cx: &mut Context<Self>) {
        let Some(MoveDialogState {
            kind,
            source,
            pending: Some(pending),
            ..
        }) = &self.state.move_dialog
        else {
            return;
        };
        let kind = *kind;
        match result {
            Ok(reencrypted) => {
                if kind == EntryTransfer::Move {
                    self.state.entries.retain(|entry| entry != source);
                }
                let destination = pending.destination.clone();
                self.close_move_dialog();
                if !self.state.entries.contains(&destination) {
                    self.state.entries.push(destination.clone());
                }
                self.state.entries.sort_by_cached_key(|entry| {
                    (entry.name().to_lowercase(), entry.name().to_owned())
                });
                self.state.query.clear();
                self.state.selection = 0..0;
                self.state.marked = None;
                Self::add_folder_paths(destination.folder(), &mut self.state.expanded_folders);
                self.filter(cx);
                if let Some(index) = self
                    .state
                    .entries
                    .iter()
                    .position(|entry| *entry == destination)
                {
                    self.choose(index, cx);
                    self.state
                        .list_scroll
                        .scroll_to_item(self.state.sidebar_cursor, ScrollStrategy::Center);
                }
                self.set_message(i18n::text(match (kind, reencrypted) {
                    (EntryTransfer::Move, false) => "move-entry-complete",
                    (EntryTransfer::Move, true) => "move-entry-reencrypted",
                    (EntryTransfer::Duplicate, false) => "duplicate-entry-complete",
                    (EntryTransfer::Duplicate, true) => "duplicate-entry-reencrypted",
                }));
            }
            Err(error) => {
                self.close_move_dialog();
                let incomplete = matches!(&error, Error::MoveIncomplete);
                if incomplete
                    || matches!(
                        &error,
                        Error::EntryAlreadyExists
                            | Error::EntryNotFound
                            | Error::EntryConflict
                            | Error::RecipientPolicyChanged
                    )
                {
                    self.refresh(cx);
                }
                self.set_error(if incomplete && kind == EntryTransfer::Duplicate {
                    i18n::text("duplicate-entry-incomplete")
                } else {
                    i18n::core_error(&error)
                });
            }
        }
        cx.notify();
    }
}

fn folder_choices(entries: &[Entry]) -> Vec<String> {
    let mut folders = HashSet::from([String::new()]);
    for entry in entries {
        PassApp::add_folder_paths(entry.folder(), &mut folders);
    }
    let mut folders = folders.into_iter().collect::<Vec<_>>();
    folders.sort_by_cached_key(|folder| (folder.to_lowercase(), folder.clone()));
    folders
}

impl MoveDialogState {
    pub(super) fn destination(&self, path: &str, entries: &[Entry]) -> Result<Entry, &'static str> {
        let entry = Entry::from_relative_file(format!("{}{ENTRY_SUFFIX}", path.trim()))
            .map_err(|_| "move-entry-invalid-path")?;
        if entry == self.source {
            return Err("move-entry-same-path");
        }
        if entries.contains(&entry) {
            return Err("move-entry-destination-exists");
        }
        Ok(entry)
    }
}
