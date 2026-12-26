use gpui_pass_core::{Entry, EntryRevision, Error};
use std::sync::{Arc, atomic::AtomicBool, mpsc::Receiver};
use std::time::Instant;

pub(crate) struct StoreChangeSnapshot {
    pub(crate) entries: Vec<Entry>,
    pub(crate) selected_revision: Option<(Entry, Option<EntryRevision>)>,
}

pub(crate) struct StoreChangeWatcher {
    pub(crate) _watcher: notify::RecommendedWatcher,
    pub(crate) events: Receiver<()>,
    pub(crate) failed: Arc<AtomicBool>,
}

#[derive(Default)]
pub(super) struct StoreChangeState {
    pub(super) scan: Option<Receiver<Result<StoreChangeSnapshot, Error>>>,
    pub(super) next_scan_at: Option<Instant>,
    pub(super) watcher: Option<StoreChangeWatcher>,
    pub(super) pending_event_at: Option<Instant>,
    pub(super) watcher_retry_at: Option<Instant>,
}

impl StoreChangeState {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn invalidate_scan(&mut self) {
        self.scan = None;
        self.next_scan_at = None;
    }
}
