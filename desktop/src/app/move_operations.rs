use super::*;

impl PassApp {
    pub(super) fn request_move_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.demo
            || self.state.store.is_none()
            || self.state.saving.is_some()
            || self.state.pending_confirmation.is_some()
            || self.state.move_dialog.is_some()
            || self.state.entry_edit.editing
            || self.state.session.is_pending()
            || self.state.copy_pending.is_some()
        {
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
            source,
            folder_choices(&self.state.entries),
        ));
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
        let basename = dialog.source.title().to_owned();
        self.state.custom_entry_name = if folder.is_empty() {
            basename
        } else {
            format!("{folder}/{basename}")
        };
        self.state
            .custom_entry_name_input
            .move_to_end(self.state.custom_entry_name.len());
        if let Some(dialog) = self.state.move_dialog.as_mut() {
            dialog.selected_folder = Some(folder);
        }
        cx.notify();
    }
    pub(super) fn confirm_move_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.focus.focus(window);
        let Some((source, destination)) = self.state.move_dialog.as_ref().and_then(|dialog| {
            let destination = destination_entry(self.state.custom_entry_name.trim()).ok()?;
            Some((dialog.source.clone(), destination))
        }) else {
            return;
        };
        if source == destination {
            return;
        }
        if self.state.entries.contains(&destination) {
            self.set_error(i18n::text("move-entry-destination-exists"));
            cx.notify();
            return;
        }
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
        let status = OperationStatus::working(
            "status-preparing-entry-move",
            "status-original-stays-until-destination-ready",
        );
        let pending = PendingMove::start(
            source.clone(),
            destination.clone(),
            status,
            move |cancel, progress| gpg.move_entry(&store, &source, &destination, cancel, progress),
        );
        if let Some(dialog) = &mut self.state.move_dialog {
            dialog.pending = Some(pending);
        }
        self.clear_message();
        cx.notify();
    }

    pub(super) fn cancel_move_entry(&mut self, cx: &mut Context<Self>) {
        if self.state.move_dialog.is_none() {
            return;
        }
        let running = self
            .state
            .move_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.pending.is_some());
        if running {
            if let Some(pending) = self
                .state
                .move_dialog
                .as_ref()
                .and_then(|dialog| dialog.pending.as_ref())
            {
                pending.cancellation.cancel();
            }
        } else {
            self.state.move_dialog = None;
            self.state.custom_entry_name.zeroize();
            self.state.custom_entry_name_input.reset();
        }
        cx.notify();
    }

    pub(super) fn poll_move_entry(&mut self, cx: &mut Context<Self>) {
        let result = self
            .state
            .move_dialog
            .as_ref()
            .and_then(|dialog| dialog.pending.as_ref())
            .and_then(|pending| match pending.receiver.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(Error::MoveIncomplete)),
            });
        let Some(result) = result else {
            return;
        };
        let Some(dialog) = self.state.move_dialog.take() else {
            return;
        };
        let Some(pending) = dialog.pending else {
            return;
        };
        self.state.custom_entry_name.zeroize();
        self.state.custom_entry_name_input.reset();
        let source = pending.source.clone();
        let destination = pending.destination.clone();
        match result {
            Ok(reencrypted) => {
                self.state.entries.retain(|entry| entry != &source);
                if !self.state.entries.contains(&destination) {
                    self.state.entries.push(destination.clone());
                }
                self.state.entries.sort_by_cached_key(|entry| {
                    (entry.name().to_lowercase(), entry.name().to_owned())
                });
                self.state.query.clear();
                self.state.selection = 0..0;
                self.state.marked = None;
                let mut prefix = String::new();
                for component in destination.folder().split('/') {
                    if !component.is_empty() {
                        if !prefix.is_empty() {
                            prefix.push('/');
                        }
                        prefix.push_str(component);
                        self.state.expanded_folders.insert(prefix.clone());
                    }
                }
                self.filter(cx);
                self.state.session.select(Some(destination));
                self.set_message(i18n::text(if reencrypted {
                    "move-entry-reencrypted"
                } else {
                    "move-entry-complete"
                }));
            }
            Err(error) => {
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
                self.set_error(if incomplete {
                    i18n::text("move-entry-incomplete")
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
        let mut path = String::new();
        for component in entry.folder().split('/') {
            if component.is_empty() {
                continue;
            }
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(component);
            folders.insert(path.clone());
        }
    }
    let mut folders = folders.into_iter().collect::<Vec<_>>();
    folders.sort_by_cached_key(|folder| (folder.to_lowercase(), folder.clone()));
    folders
}

pub(super) fn destination_entry(path: &str) -> Result<Entry, Error> {
    Entry::from_relative_file(format!("{}.gpg", path.trim()))
}
