use super::*;
use std::time::Duration;

const STORE_CHANGE_SCAN_INTERVAL: Duration = Duration::from_secs(10);

impl PassApp {
    pub(crate) fn invalidate_store_change_scan(&mut self) {
        self.state.store_change_scan = None;
        self.state.store_change_scan_at = None;
    }

    pub(super) fn poll_store_changes(&mut self, cx: &mut Context<Self>) {
        if self.skips_external_services() || self.state.store.is_none() {
            self.state.store_change_scan = None;
            self.state.store_change_scan_at = None;
            return;
        }
        if self.state.saving.is_some()
            || self.state.reveal.is_some()
            || self.state.copy_pending.is_some()
            || self.state.load.is_some()
            || self.state.store_picker_open
            || self.state.confirming_delete.is_some()
            || self.state.confirming_overwrite.is_some()
            || self.state.onboarding.is_some()
            || self.state.onboarding_pending.is_some()
        {
            return;
        }

        let completion = self
            .state
            .store_change_scan
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match completion {
            Some(Ok(Ok(snapshot))) => {
                self.state.store_change_scan = None;
                self.state.store_change_scan_at = Some(Instant::now() + STORE_CHANGE_SCAN_INTERVAL);
                self.apply_store_change_snapshot(snapshot, cx);
            }
            Some(Ok(Err(_))) | Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.state.store_change_scan = None;
                self.state.store_change_scan_at = Some(Instant::now() + STORE_CHANGE_SCAN_INTERVAL);
                trace!("store.external_scan_failed");
            }
            Some(Err(mpsc::TryRecvError::Empty)) => return,
            None => {}
        }

        if self.state.store_change_scan.is_some() || !self.state.active {
            return;
        }
        if self
            .state
            .store_change_scan_at
            .is_some_and(|next| next > Instant::now())
        {
            return;
        }
        self.start_store_change_scan();
    }

    fn start_store_change_scan(&mut self) {
        let Some(store) = self.state.store.clone() else {
            return;
        };
        let selected = self.state.session.selected().cloned();
        let (sender, receiver) = mpsc::sync_channel(1);
        self.state.store_change_scan = Some(receiver);
        self.state.store_change_scan_at = None;
        std::thread::spawn(move || {
            let result = store.entries().map(|entries| {
                let selected_revision = selected.map(|entry| {
                    let revision = store.entry_revision(&entry).ok();
                    (entry, revision)
                });
                StoreChangeSnapshot {
                    entries,
                    selected_revision,
                }
            });
            let _ = sender.send(result);
        });
    }

    fn apply_store_change_snapshot(
        &mut self,
        snapshot: StoreChangeSnapshot,
        cx: &mut Context<Self>,
    ) {
        let selected = self.state.session.selected().cloned();
        let selected_is_active =
            self.state.editing_entry || self.state.session.revealed(Instant::now()).is_some();
        let selected_revision_changed =
            snapshot
                .selected_revision
                .as_ref()
                .is_some_and(|(entry, revision)| {
                    selected.as_ref() == Some(entry)
                        && selected_is_active
                        && (if self.state.editing_entry {
                            self.state.edit_revision
                        } else {
                            self.state.revealed_revision
                        }) != *revision
                });

        if selected_revision_changed {
            self.state.session.hide();
            self.state.reveal = None;
            self.state.revealed_revision = None;
            if self.state.editing_entry {
                self.state.edit_conflict = true;
            }
        }

        if self.state.entries == snapshot.entries {
            if selected_revision_changed {
                cx.notify();
            }
            return;
        }

        let filtered =
            super::app_sidebar::matching_entry_indices(&snapshot.entries, &self.state.query);
        let next_selected = selection_after_external_scan(
            selected.clone(),
            &snapshot.entries,
            &filtered,
            self.state.editing_entry,
        );
        if next_selected != selected {
            self.state.session.select(next_selected);
            self.state.reveal = None;
            self.state.revealed_revision = None;
        }
        self.state.entries = snapshot.entries;
        self.state.filtered = filtered;
        self.state.sidebar_rows.clear();
        self.state.sidebar_cursor = 0;
        self.rebuild_sidebar_rows();
        self.state
            .list_scroll
            .scroll_to_item(self.state.sidebar_cursor, ScrollStrategy::Center);
        cx.notify();
    }
}

fn selection_after_external_scan(
    selected: Option<Entry>,
    entries: &[Entry],
    filtered: &[usize],
    editing: bool,
) -> Option<Entry> {
    if let Some(selected) = selected {
        if editing || entries.iter().any(|entry| entry == &selected) {
            return Some(selected);
        }
    }
    filtered.first().map(|index| entries[*index].clone())
}

#[cfg(test)]
mod tests {
    use super::selection_after_external_scan;
    use crate::Entry;

    fn entry(name: &str) -> Entry {
        Entry::from_relative_file(format!("{name}.gpg")).unwrap()
    }

    #[test]
    fn external_additions_keep_the_current_selection() {
        let selected = entry("selected");
        let entries = vec![entry("added"), selected.clone()];
        assert_eq!(
            selection_after_external_scan(Some(selected.clone()), &entries, &[0, 1], false),
            Some(selected)
        );
    }

    #[test]
    fn external_removal_selects_an_available_entry() {
        let entries = vec![entry("remaining")];
        assert_eq!(
            selection_after_external_scan(Some(entry("removed")), &entries, &[0], false),
            Some(entry("remaining"))
        );
    }

    #[test]
    fn external_removal_does_not_discard_an_active_edit() {
        let selected = entry("removed");
        let entries = vec![entry("remaining")];
        assert_eq!(
            selection_after_external_scan(Some(selected.clone()), &entries, &[0], true),
            Some(selected)
        );
    }
}
