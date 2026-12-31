//! Shared, bounded status reporting for background operations.
use std::{
    sync::{Arc, Mutex},
    time::Instant,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Working,
    Attention,
}

/// `title` and `detail` are application-owned localization identifiers resolved by the UI.
/// Secret text, raw subprocess diagnostics, key IDs, and filenames cannot be passed here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationStatus {
    pub kind: StatusKind,
    pub title: &'static str,
    pub detail: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardEvent {
    PinentryOpened,
    CardDetected,
    InsertionRequested,
    NoCardAvailable,
    NoReaderAvailable,
    CardBusy,
    AgentBusy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardObservation {
    pub event: CardEvent,
    pub observed_at: Instant,
}

impl OperationStatus {
    pub const fn working(title: &'static str, detail: &'static str) -> Self {
        Self {
            kind: StatusKind::Working,
            title,
            detail,
        }
    }

    pub const fn attention(title: &'static str, detail: &'static str) -> Self {
        Self {
            kind: StatusKind::Attention,
            title,
            detail,
        }
    }
}

/// Numeric fields only. The GnuPG location and recipient fields can identify a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpgCodes {
    pub error: Option<u32>,
    pub failure: Option<u32>,
    pub recipient_reason: Option<u8>,
}

/// A latest-value slot: status floods cannot build an unbounded event queue.
/// Create a fresh slot per operation so obsolete workers cannot update a newer operation's UI.
struct ProgressState {
    status: OperationStatus,
    card_observation: Option<CardObservation>,
    codes: GpgCodes,
}

#[derive(Clone)]
pub struct OperationProgress(
    Arc<Mutex<ProgressState>>,
    #[cfg(all(test, unix))] Arc<std::sync::Condvar>,
);

impl OperationProgress {
    pub fn new(initial: OperationStatus) -> Self {
        Self(
            Arc::new(Mutex::new(ProgressState {
                status: initial,
                card_observation: None,
                codes: GpgCodes::default(),
            })),
            #[cfg(all(test, unix))]
            Arc::default(),
        )
    }

    pub fn update(&self, status: OperationStatus) {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .status = status;
        #[cfg(all(test, unix))]
        self.1.notify_all();
    }

    #[cfg(all(test, unix))]
    pub(crate) fn wait_for_status(&self, title: &str) {
        let (state, _) = self
            .1
            .wait_timeout_while(
                self.0.lock().unwrap(),
                std::time::Duration::from_secs(2),
                |state| state.status.title != title,
            )
            .unwrap();
        assert_eq!(state.status.title, title, "operation hint was not received");
    }

    pub fn gpg_codes(&self) -> GpgCodes {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .codes
    }

    pub(crate) fn update_codes(&self, update: impl FnOnce(&mut GpgCodes)) {
        update(
            &mut self
                .0
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .codes,
        );
    }

    pub fn snapshot(&self) -> OperationStatus {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .status
    }

    pub(crate) fn observe_card(&self, event: CardEvent) {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .card_observation = Some(CardObservation {
            event,
            observed_at: Instant::now(),
        });
    }

    pub fn card_observation(&self) -> Option<CardObservation> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .card_observation
    }
}
