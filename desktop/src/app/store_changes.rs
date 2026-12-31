use super::*;
use crate::store_change_state::{StoreChangeSnapshot, StoreChangeWatcher};
use notify::{RecursiveMode, Watcher};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

const STORE_CHANGE_RECOVERY_INTERVAL: Duration = Duration::from_secs(5 * 60);
const STORE_CHANGE_FALLBACK_INTERVAL: Duration = Duration::from_secs(10);
const STORE_CHANGE_DEBOUNCE: Duration = Duration::from_millis(200);
const STORE_WATCHER_RETRY_INTERVAL: Duration = Duration::from_secs(60);

fn create_store_change_watcher(
    path: &Path,
    wake: async_channel::Sender<()>,
) -> notify::Result<StoreChangeWatcher> {
    let (sender, events) = mpsc::sync_channel(1);
    let failed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let callback_failed = Arc::clone(&failed);
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        let notify = match result {
            Ok(event) => event_affects_store(&event.kind, &event.paths),
            Err(_) => {
                callback_failed.store(true, Ordering::Release);
                true
            }
        };
        if notify && sender.try_send(()).is_ok() {
            let _ = wake.try_send(());
        }
    })?;
    watcher.watch(path, RecursiveMode::Recursive)?;
    Ok(StoreChangeWatcher {
        _watcher: watcher,
        events,
        failed,
    })
}

impl PassApp {
    pub(crate) fn invalidate_store_change_scan(&mut self) {
        self.state.store_changes.invalidate_scan();
    }

    fn store_checks_paused(&self) -> bool {
        self.state.foreground_crypto_active()
            || self.state.load.is_some()
            || self.state.store_picker.is_some()
            || self.state.pending_confirmation.is_some()
            || self.state.move_dialog.is_some()
            || self.state.onboarding.is_some()
    }

    pub(super) fn next_store_check(&self, now: Instant) -> Option<Instant> {
        if self.state.store.is_none() || self.store_checks_paused() {
            return None;
        }
        let changes = &self.state.store_changes;
        if changes.scan.is_some() {
            return Some(now + constants::ACTIVE_POLL_INTERVAL);
        }
        changes
            .watcher_retry_at
            .into_iter()
            .chain(self.store_scan_deadline(now))
            .min()
    }

    fn store_scan_deadline(&self, now: Instant) -> Option<Instant> {
        let changes = &self.state.store_changes;
        self.state.active.then(|| {
            let recovery = changes.next_scan_at.unwrap_or(now);
            changes
                .pending_event_at
                .map_or(recovery, |event| event.min(recovery))
        })
    }

    pub(super) fn poll_store_changes(&mut self, cx: &mut Context<Self>) {
        if self.state.store.is_none() {
            self.state.store_changes.reset();
            return;
        }

        let now = cx.background_executor().now();
        let watcher = self.state.store_changes.watcher.as_ref();
        let watcher_failed = watcher.is_some_and(|watcher| watcher.failed.load(Ordering::Acquire));
        let event = watcher.map(|watcher| watcher.events.try_recv());
        if watcher_failed || matches!(event, Some(Err(mpsc::TryRecvError::Disconnected))) {
            self.fail_store_watcher();
        } else if matches!(event, Some(Ok(()))) {
            self.debounce_store_change(now);
        }
        if self.store_checks_paused() {
            return;
        }

        if self.state.store_changes.watcher.is_none()
            && self
                .state
                .store_changes
                .watcher_retry_at
                .is_some_and(|retry_at| retry_at <= now)
            && let Some(path) = self
                .state
                .store
                .as_ref()
                .map(|store| store.root().to_path_buf())
        {
            self.start_store_change_watcher(path);
        }

        let completion = self
            .state
            .store_changes
            .scan
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match completion {
            Some(Ok(Ok(snapshot))) => {
                self.apply_store_change_snapshot(snapshot, cx);
            }
            Some(Ok(Err(_))) | Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.schedule_next_store_scan(now);
                trace!("store.external_scan_failed");
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }

        if self.state.store_changes.scan.is_none()
            && self
                .store_scan_deadline(now)
                .is_some_and(|deadline| deadline <= now)
        {
            self.start_store_change_scan();
        }
    }

    pub(super) fn start_store_change_watcher(&mut self, path: PathBuf) {
        match create_store_change_watcher(&path, self.wake.clone()) {
            Ok(watcher) => {
                self.state.store_changes.watcher = Some(watcher);
                self.state.store_changes.watcher_retry_at = None;
                self.state.store_changes.pending_event_at = Some(Instant::now());
                self.state.store_changes.next_scan_at = Some(Instant::now());
            }
            Err(_) => self.fail_store_watcher(),
        }
    }

    fn fail_store_watcher(&mut self) {
        let now = Instant::now();
        self.state.store_changes.watcher = None;
        self.state.store_changes.watcher_retry_at = Some(now + STORE_WATCHER_RETRY_INTERVAL);
        self.state.store_changes.pending_event_at = Some(now);
        self.state.store_changes.next_scan_at = Some(now);
        trace!("store.watcher.failed");
    }

    fn debounce_store_change(&mut self, now: Instant) {
        self.state.store_changes.pending_event_at = Some(now + STORE_CHANGE_DEBOUNCE);
    }

    fn schedule_next_store_scan(&mut self, now: Instant) {
        self.state.store_changes.scan = None;
        let interval = if self.state.store_changes.watcher.is_some() {
            STORE_CHANGE_RECOVERY_INTERVAL
        } else {
            STORE_CHANGE_FALLBACK_INTERVAL
        };
        self.state.store_changes.next_scan_at = Some(now + interval);
    }

    fn start_store_change_scan(&mut self) {
        let Some(store) = self.state.store.clone() else {
            return;
        };
        let selected = self.state.session.selected().cloned();
        let (sender, receiver) = mpsc::sync_channel(1);
        self.state.store_changes.scan = Some(receiver);
        self.state.store_changes.next_scan_at = None;
        self.state.store_changes.pending_event_at = None;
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
        let now = cx.background_executor().now();
        self.schedule_next_store_scan(now);
        let selected = self.state.session.selected();
        let selected_revision_changed =
            snapshot
                .selected_revision
                .as_ref()
                .is_some_and(|(entry, revision)| {
                    if selected != Some(entry) {
                        return false;
                    }
                    if self.state.entry_edit.editing {
                        self.state.entry_edit.revision != *revision
                    } else if let Some(qr_revision) = self.state.qr.entry_revision() {
                        Some(qr_revision) != *revision
                    } else {
                        self.state.session.revealed(now).is_some()
                            && self.state.revealed_revision != *revision
                    }
                });

        if selected_revision_changed {
            self.clear_qr();
            self.state.reveal = None;
            self.state.revealed_revision = None;
            if self.state.entry_edit.dirty {
                self.state.session.invalidate_original();
                self.state.entry_edit.conflict = true;
            } else {
                self.state.session.hide();
                self.clear_edit();
            }
        }

        if self.state.entries == snapshot.entries {
            if selected_revision_changed {
                cx.notify();
            }
            return;
        }

        self.clear_qr();
        self.state.entries = snapshot.entries;
        self.state.update_filtered();
        let selected = self.state.session.selected();
        let next_selected = selection_after_external_scan(
            selected,
            &self.state.entries,
            &self.state.filtered,
            self.state.entry_edit.editing,
        );
        if next_selected != selected {
            self.state.session.select(next_selected.cloned());
            self.state.reveal = None;
            self.state.revealed_revision = None;
        }
        self.reset_sidebar_rows();
        self.state
            .list_scroll
            .scroll_to_item(self.state.sidebar_cursor, ScrollStrategy::Center);
        cx.notify();
    }
}

fn event_affects_store(kind: &notify::EventKind, paths: &[PathBuf]) -> bool {
    if matches!(kind, notify::EventKind::Access(_)) {
        return false;
    }
    paths.is_empty()
        || paths.iter().any(|path| {
            !path.components().any(|component| {
                matches!(
                    component,
                    std::path::Component::Normal(name)
                        if name == ".git" || name == ".extensions"
                )
            })
        })
}

fn selection_after_external_scan<'a>(
    selected: Option<&'a Entry>,
    entries: &'a [Entry],
    filtered: &[usize],
    editing: bool,
) -> Option<&'a Entry> {
    if let Some(selected) = selected
        && (editing || entries.contains(selected))
    {
        return Some(selected);
    }
    filtered.first().map(|index| &entries[*index])
}

#[cfg(test)]
mod tests {
    include!("../tests/store_changes.rs");
}
