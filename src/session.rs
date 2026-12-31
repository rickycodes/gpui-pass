use crate::{Cancellation, Entry, OperationProgress, OperationStatus, Secret};
use std::time::{Duration, Instant};

pub const REVEAL_DURATION: Duration = Duration::from_secs(30);

/// Request identity prevents late decryptions from repopulating a hidden or changed entry.
pub struct RevealRequest {
    id: u64,
    pub entry: Entry,
    pub cancellation: Cancellation,
    pub progress: OperationProgress,
}

struct PendingReveal {
    cancellation: Cancellation,
    progress: OperationProgress,
}

pub struct Session<T = Instant> {
    selected: Option<Entry>,
    generation: u64,
    pending: Option<PendingReveal>,
    visible: Option<Secret>,
    deadline: Option<T>,
}

impl<T> Default for Session<T> {
    fn default() -> Self {
        Self {
            selected: None,
            generation: 0,
            pending: None,
            visible: None,
            deadline: None,
        }
    }
}

impl<T> Session<T> {
    pub fn selected(&self) -> Option<&Entry> {
        self.selected.as_ref()
    }
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }
    pub fn pending_status(&self) -> Option<OperationStatus> {
        self.pending
            .as_ref()
            .map(|pending| pending.progress.snapshot())
    }
    pub fn select(&mut self, entry: Option<Entry>) {
        self.hide();
        self.selected = entry;
    }
    pub fn hide(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(pending) = self.pending.take() {
            pending.cancellation.cancel();
        }
        self.visible = None;
        self.deadline = None;
    }
    /// Drop a stale original without removing the timeout on an unsaved edit.
    pub fn invalidate_original(&mut self) {
        self.visible = None;
    }
    pub fn begin_reveal(&mut self) -> Option<RevealRequest> {
        let entry = self.selected.clone()?;
        self.hide();
        let cancellation = Cancellation::default();
        let progress = OperationProgress::new(crate::gpg_status::UNLOCKING);
        self.pending = Some(PendingReveal {
            cancellation: cancellation.clone(),
            progress: progress.clone(),
        });
        Some(RevealRequest {
            id: self.generation,
            entry,
            cancellation,
            progress,
        })
    }
    pub fn finish_reveal(
        &mut self,
        request: &RevealRequest,
        secret: Secret,
        active: bool,
        now: T,
    ) -> bool
    where
        T: std::ops::Add<Duration, Output = T>,
    {
        if !self.is_current(request) {
            return false;
        }
        self.pending = None;
        if !active {
            return false;
        }
        self.visible = Some(secret);
        self.deadline = Some(now + REVEAL_DURATION);
        true
    }
    pub fn fail_reveal(&mut self, request: &RevealRequest) -> bool {
        if !self.is_current(request) {
            return false;
        }
        self.pending = None;
        true
    }
    fn is_current(&self, request: &RevealRequest) -> bool {
        self.generation == request.id
            && self.pending.is_some()
            && !request.cancellation.is_cancelled()
            && self.selected.as_ref() == Some(&request.entry)
    }
    pub fn deactivate(&mut self) {
        // Pinentry may take focus during an ongoing request. Let it finish, but only
        // publish its result if the app has regained focus at completion.
        if self.deadline.is_some() {
            self.hide();
        }
    }
}

impl<T: Ord> Session<T> {
    pub fn expire(&mut self, now: T) -> bool {
        if self
            .deadline
            .as_ref()
            .is_some_and(|deadline| &now >= deadline)
        {
            self.hide();
            true
        } else {
            false
        }
    }
    pub fn revealed(&self, now: T) -> Option<&Secret> {
        self.visible
            .as_ref()
            .filter(|_| self.reveal_deadline(&now).is_some())
    }

    pub fn reveal_deadline(&self, now: &T) -> Option<&T> {
        self.deadline.as_ref().filter(|deadline| now < *deadline)
    }

    /// Only actual edits extend the reveal. Late input must never revive it.
    pub fn record_edit(&mut self, now: T) -> bool
    where
        T: std::ops::Add<Duration, Output = T>,
    {
        if self.reveal_deadline(&now).is_none() {
            return false;
        }
        self.deadline = Some(now + REVEAL_DURATION);
        true
    }
}

impl Session<Instant> {
    /// Advance an existing reveal only. A late write must never reopen a secret.
    pub fn accept_saved_edit(&mut self, entry: &Entry, secret: Secret, now: Instant) -> bool {
        if self.selected() != Some(entry) || !self.record_edit(now) {
            return false;
        }
        self.visible = Some(secret);
        true
    }

    pub fn remaining_seconds(&self, now: Instant) -> u64 {
        self.deadline.as_ref().map_or(0, |deadline| {
            deadline
                .saturating_duration_since(now)
                .as_secs()
                .saturating_add(1)
                .min(REVEAL_DURATION.as_secs())
        })
    }
}

impl<T> Drop for Session<T> {
    fn drop(&mut self) {
        self.hide();
    }
}
