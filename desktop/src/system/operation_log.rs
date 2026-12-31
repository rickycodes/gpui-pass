//! Only operation labels, fixed error IDs and numeric status fields reach diagnostics.
use crate::{CardConnection, Error, OperationProgress, i18n, trace};
use std::{
    fmt,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

static NEXT_OPERATION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Default)]
struct CardSnapshot {
    connection: CardConnection,
    usb: Option<bool>,
    details: bool,
}

// Workers can finish after their UI receiver is gone. Share no card identity or store state.
#[derive(Default)]
pub(crate) struct OperationLog(Arc<Mutex<CardSnapshot>>);

impl OperationLog {
    pub(crate) fn update(&self, connection: CardConnection, usb: Option<bool>, details: bool) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = CardSnapshot {
            connection,
            usb,
            details,
        };
    }

    pub(crate) fn start(&self, kind: &'static str) -> Operation {
        let id = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        trace!("operation.start id={id} kind={kind}");
        Operation {
            id,
            kind,
            started: Instant::now(),
            card: self.0.clone(),
        }
    }
}

pub(crate) struct Operation {
    id: u64,
    kind: &'static str,
    started: Instant,
    card: Arc<Mutex<CardSnapshot>>,
}

impl Operation {
    pub(crate) fn finish<T>(
        self,
        result: Result<T, Error>,
        progress: Option<&OperationProgress>,
    ) -> Result<T, Error> {
        let elapsed = self.started.elapsed().as_millis();
        let Self { id, kind, .. } = self;
        match &result {
            Ok(_) => trace!("operation.success id={id} kind={kind} elapsed_ms={elapsed}"),
            Err(Error::Cancelled) => {
                trace!("operation.cancelled id={id} kind={kind} elapsed_ms={elapsed}")
            }
            Err(error) => {
                let card = *self.card.lock().unwrap_or_else(|e| e.into_inner());
                let failure = Failure {
                    error,
                    progress,
                    card,
                };
                trace!("operation.failed id={id} kind={kind} elapsed_ms={elapsed} {failure}");
            }
        }
        result
    }
}

struct Failure<'a> {
    error: &'a Error,
    progress: Option<&'a OperationProgress>,
    card: CardSnapshot,
}

impl fmt::Display for Failure<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let CardSnapshot {
            connection,
            usb,
            details,
        } = self.card;
        let usb = usb.map_or(
            "unknown",
            |present| if present { "present" } else { "absent" },
        );
        write!(
            f,
            "error={} card={connection:?} usb={usb} details={details}",
            i18n::core_error_id(self.error)
        )?;
        if let Some(progress) = self.progress {
            let codes = progress.gpg_codes();
            if let Some(code) = codes.error {
                write!(f, " gpg_error={code}")?;
            }
            if let Some(code) = codes.failure {
                write!(f, " gpg_failure={code}")?;
            }
            if let Some(reason) = codes.recipient_reason {
                write!(f, " recipient_reason={reason}")?;
            }
            if let Some(card) = progress.card_observation() {
                write!(f, " last_card_event={:?}", card.event)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_details_and_status_text_do_not_reach_the_log() {
        let error = Error::Io(std::io::Error::other("sensitive entry name"));
        let progress =
            OperationProgress::new(crate::OperationStatus::working("private", "metadata"));
        let failure = Failure {
            error: &error,
            progress: Some(&progress),
            card: CardSnapshot {
                connection: CardConnection::Connected,
                usb: Some(false),
                details: false,
            },
        };
        assert_eq!(
            failure.to_string(),
            "error=error-store-access card=Connected usb=absent details=false"
        );
    }
}
