use crate::diagnostics::trace;
use std::{
    cell::Cell,
    collections::HashSet,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};
static NEXT_PROBE: AtomicU64 = AtomicU64::new(1);

/// Physical connection identity. Refresh requests do not change this identity.
#[derive(Default)]
pub(crate) struct CardRefresh {
    presence: Option<bool>,
    usb_devices: Option<HashSet<String>>,
    generation: u64,
    misses: u8,
    disconnected_workers: u8,
}

impl CardRefresh {
    pub fn observe(&mut self, present: bool) {
        if self.presence != Some(present) {
            self.presence = Some(present);
            self.identity_changed();
        }
    }

    pub fn observe_usb_devices(&mut self, devices: &HashSet<String>) -> bool {
        let identity_changed = self
            .usb_devices
            .as_ref()
            .is_some_and(|known| known != devices);
        self.usb_devices = Some(devices.clone());
        let presence_changed = self.presence != Some(!devices.is_empty());
        if presence_changed {
            self.observe(!devices.is_empty());
        } else if identity_changed {
            self.identity_changed();
        }
        presence_changed || identity_changed
    }

    pub fn identity_changed(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.misses = 0;
        self.disconnected_workers = 0;
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn details_delayed(&self) -> bool {
        self.misses >= 4 || self.disconnected_workers >= 4
    }

    pub fn retry_delay(&mut self) -> Duration {
        next_retry_delay(&mut self.misses)
    }

    pub fn disconnected_retry_delay(&mut self) -> Duration {
        next_retry_delay(&mut self.disconnected_workers)
    }

    pub fn probe_completed(&mut self) {
        self.disconnected_workers = 0;
    }

    pub fn completed(&mut self) {
        self.misses = 0;
    }
}

fn next_retry_delay(attempts: &mut u8) -> Duration {
    let delay = match *attempts {
        0 => Duration::from_millis(250),
        1 => Duration::from_millis(500),
        2 => Duration::from_secs(1),
        _ => Duration::from_secs(3),
    };
    *attempts = attempts.saturating_add(1);
    delay
}

pub(crate) enum ProbeResult<T> {
    Current(T),
    Stale,
    Disconnected,
}

/// Keep the receiver until completion, even after unplugging: dropping a
/// receiver does not stop its worker from accessing the card.
pub(crate) struct CardProbe<T> {
    generation: u64,
    receiver: Receiver<T>,
    id: u64,
    started: Instant,
    last_report: Cell<Instant>,
}

impl<T> CardProbe<T> {
    pub fn new(kind: &'static str, generation: u64, receiver: Receiver<T>) -> Self {
        let id = NEXT_PROBE.fetch_add(1, Ordering::Relaxed);
        let started = Instant::now();
        trace!("probe.start id={id} kind={kind} generation={generation}");
        Self {
            generation,
            receiver,
            id,
            started,
            last_report: Cell::new(started),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn take_result(
        slot: &mut Option<Self>,
        refresh: &CardRefresh,
    ) -> Option<ProbeResult<T>> {
        let result = slot.as_ref()?.poll(refresh)?;
        *slot = None;
        Some(result)
    }

    fn poll(&self, refresh: &CardRefresh) -> Option<ProbeResult<T>> {
        match self.receiver.try_recv() {
            Ok(value) => {
                let current = self.generation == refresh.generation();
                trace!(
                    "probe.received id={} generation={} current_generation={} accepted={} elapsed_ms={}",
                    self.id,
                    self.generation,
                    refresh.generation(),
                    current,
                    self.started.elapsed().as_millis()
                );
                Some(if current {
                    ProbeResult::Current(value)
                } else {
                    ProbeResult::Stale
                })
            }
            Err(TryRecvError::Empty) => {
                if self.last_report.get().elapsed() >= Duration::from_secs(5) {
                    trace!(
                        "probe.waiting id={} elapsed_ms={}",
                        self.id,
                        self.started.elapsed().as_millis()
                    );
                    self.last_report.set(Instant::now());
                }
                None
            }
            Err(TryRecvError::Disconnected) => {
                let current = self.generation == refresh.generation();
                trace!(
                    "probe.disconnected id={} generation={} current_generation={} accepted={} elapsed_ms={}",
                    self.id,
                    self.generation,
                    refresh.generation(),
                    current,
                    self.started.elapsed().as_millis()
                );
                Some(if current {
                    ProbeResult::Disconnected
                } else {
                    ProbeResult::Stale
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn late_result_from_before_reinsertion_is_discarded() {
        let mut refresh = CardRefresh::default();
        refresh.observe(true);
        let (sender, receiver) = mpsc::channel();
        let old = CardProbe::new("fixture", refresh.generation(), receiver);
        refresh.observe(false);
        refresh.observe(true);
        sender.send("old card details").unwrap();
        assert!(matches!(old.poll(&refresh), Some(ProbeResult::Stale)));
        let (sender, receiver) = mpsc::channel();
        let current = CardProbe::new("fixture", refresh.generation(), receiver);
        sender.send("current card details").unwrap();
        assert!(matches!(
            current.poll(&refresh),
            Some(ProbeResult::Current("current card details"))
        ));
    }

    #[test]
    fn duplicate_presence_events_do_not_discard_good_details() {
        let mut refresh = CardRefresh::default();
        refresh.observe(true);
        let (sender, receiver) = mpsc::channel();
        let probe = CardProbe::new("fixture", refresh.generation(), receiver);
        for _ in 0..10 {
            refresh.observe(true);
        }
        sender.send("details").unwrap();
        assert!(matches!(
            probe.poll(&refresh),
            Some(ProbeResult::Current("details"))
        ));
    }
    #[test]
    fn changed_usb_device_set_invalidates_old_probe_even_when_presence_remains() {
        let mut refresh = CardRefresh::default();
        let first = ["port-a".into(), "port-b".into()].into();
        assert!(refresh.observe_usb_devices(&first));
        let (sender, receiver) = mpsc::channel();
        let old = CardProbe::new("fixture", refresh.generation(), receiver);

        let remaining = ["port-b".into()].into();
        assert!(refresh.observe_usb_devices(&remaining));
        sender.send("old card details").unwrap();
        assert!(matches!(old.poll(&refresh), Some(ProbeResult::Stale)));

        let generation = refresh.generation();
        assert!(!refresh.observe_usb_devices(&remaining));
        assert_eq!(refresh.generation(), generation);
    }

    #[test]
    fn slow_enumeration_keeps_retrying_with_bounded_frequency() {
        let mut refresh = CardRefresh::default();
        refresh.observe(true);
        assert_eq!(refresh.retry_delay(), Duration::from_millis(250));
        assert_eq!(refresh.retry_delay(), Duration::from_millis(500));
        assert_eq!(refresh.retry_delay(), Duration::from_secs(1));
        assert!(!refresh.details_delayed());
        for _ in 0..300 {
            assert_eq!(refresh.retry_delay(), Duration::from_secs(3));
        }
        assert!(refresh.details_delayed());
        refresh.observe(false);
        assert!(!refresh.details_delayed());
        refresh.observe(true);
        assert_eq!(refresh.retry_delay(), Duration::from_millis(250));
    }

    #[test]
    fn crashed_worker_is_distinct_from_one_still_running() {
        let refresh = CardRefresh::default();
        let (sender, receiver) = mpsc::channel::<()>();
        let probe = CardProbe::new("fixture", refresh.generation(), receiver);
        assert!(probe.poll(&refresh).is_none());
        drop(sender);
        assert!(matches!(
            probe.poll(&refresh),
            Some(ProbeResult::Disconnected)
        ));
    }
    #[test]
    fn disconnected_worker_retries_back_off_and_reset_after_recovery() {
        let mut refresh = CardRefresh::default();
        assert_eq!(
            refresh.disconnected_retry_delay(),
            Duration::from_millis(250)
        );
        assert_eq!(
            refresh.disconnected_retry_delay(),
            Duration::from_millis(500)
        );
        assert_eq!(refresh.disconnected_retry_delay(), Duration::from_secs(1));
        for _ in 0..300 {
            assert_eq!(refresh.disconnected_retry_delay(), Duration::from_secs(3));
        }
        refresh.probe_completed();
        assert_eq!(
            refresh.disconnected_retry_delay(),
            Duration::from_millis(250)
        );
    }

    #[test]
    fn disconnected_stale_probe_is_discarded_without_backoff() {
        let mut refresh = CardRefresh::default();
        refresh.observe(true);
        let (sender, receiver) = mpsc::channel::<()>();
        let probe = CardProbe::new("fixture", refresh.generation(), receiver);
        refresh.observe(false);
        drop(sender);
        assert!(matches!(probe.poll(&refresh), Some(ProbeResult::Stale)));
    }
}
