//! One timed clipboard lease shared by entry, generated, and editor copies.
use gpui::ClipboardItem;
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

static NEXT_CLIPBOARD_ID: AtomicU64 = AtomicU64::new(0);

pub const DEFAULT_CLIPBOARD_DURATION: Duration = Duration::from_secs(45);

#[derive(Default)]
pub struct ClipboardState {
    lease: Option<Lease>,
}

struct Lease {
    expected: Zeroizing<String>,
    identity: String,
    previous: Option<ClipboardItem>,
    source: String,
    deadline: Instant,
}

pub fn clipboard_deadline(now: Instant, seconds: Option<&str>) -> Instant {
    seconds
        .and_then(|value| value.parse::<u64>().ok())
        .and_then(|seconds| now.checked_add(Duration::from_secs(seconds)))
        .unwrap_or(now + DEFAULT_CLIPBOARD_DURATION)
}

impl ClipboardState {
    pub fn active(&self) -> bool {
        self.lease.is_some()
    }
    pub fn source(&self) -> Option<&str> {
        self.lease.as_ref().map(|lease| lease.source.as_str())
    }
    pub fn remaining_seconds(&self, now: Instant) -> Option<u64> {
        self.lease.as_ref().map(|lease| {
            let remaining = lease.deadline.saturating_duration_since(now);
            remaining.as_secs() + u64::from(remaining.subsec_nanos() != 0)
        })
    }

    pub fn copy(
        &mut self,
        content: String,
        source: String,
        current: Option<ClipboardItem>,
        deadline: Instant,
    ) -> ClipboardItem {
        let previous = match self.lease.take() {
            Some(lease) if owns(&lease, current.as_ref()) => lease.previous,
            _ => current,
        };
        let identity = clipboard_identity();
        let item = ClipboardItem::new_string_with_metadata(content.clone(), identity.clone());
        self.lease = Some(Lease {
            expected: Zeroizing::new(content),
            identity,
            previous,
            source,
            deadline,
        });
        item
    }

    /// Forget a replaced clipboard immediately; restore only our own expired value.
    pub fn poll(&mut self, current: Option<ClipboardItem>, now: Instant) -> Option<ClipboardItem> {
        let lease = self.lease.as_ref()?;
        if now >= lease.deadline {
            return self.restore(current);
        }
        if !owns(lease, current.as_ref()) {
            self.lease = None;
        }
        None
    }

    pub fn restore(&mut self, current: Option<ClipboardItem>) -> Option<ClipboardItem> {
        let lease = self.lease.take()?;
        owns(&lease, current.as_ref()).then(|| {
            lease
                .previous
                .unwrap_or_else(|| ClipboardItem::new_string(String::new()))
        })
    }
}

fn clipboard_identity() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "gpui-pass-clipboard-{}-{timestamp:x}-{}",
        std::process::id(),
        NEXT_CLIPBOARD_ID.fetch_add(1, Ordering::Relaxed)
    )
}

fn owns(lease: &Lease, current: Option<&ClipboardItem>) -> bool {
    let Some(item) = current else {
        return false;
    };
    let [gpui::ClipboardEntry::String(entry)] = item.entries() else {
        return false;
    };
    item.metadata() == Some(&lease.identity)
        && !entry.text().is_empty()
        && entry.text().as_str() == lease.expected.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn repeated_copies_restore_original_and_keep_source(cx: &mut gpui::TestAppContext) {
        let now = cx.background_executor.now();
        let mut state = ClipboardState::default();
        let first = state.copy(
            "secret A".into(),
            "A".into(),
            Some(ClipboardItem::new_string("original".into())),
            now + Duration::from_secs(5),
        );
        let second = state.copy(
            "secret B".into(),
            "B".into(),
            Some(first),
            now + Duration::from_secs(10),
        );
        assert_eq!(state.source(), Some("B"));
        assert_eq!(state.remaining_seconds(now), Some(10));
        assert_eq!(
            state
                .poll(Some(second), now + Duration::from_secs(10))
                .unwrap()
                .text()
                .as_deref(),
            Some("original")
        );
        assert!(!state.active());
    }

    #[gpui::test]
    fn external_copy_is_preserved_and_indicator_disappears(cx: &mut gpui::TestAppContext) {
        let now = cx.background_executor.now();
        let mut state = ClipboardState::default();
        state.copy(
            "secret".into(),
            "A".into(),
            None,
            now + Duration::from_secs(5),
        );
        assert!(
            state
                .poll(Some(ClipboardItem::new_string("new content".into())), now)
                .is_none()
        );
        assert!(!state.active());
    }

    #[gpui::test]
    fn identical_external_copy_is_not_mistaken_for_our_lease(cx: &mut gpui::TestAppContext) {
        let now = cx.background_executor.now();
        let mut state = ClipboardState::default();
        state.copy(
            "secret".into(),
            "A".into(),
            None,
            now + Duration::from_secs(5),
        );

        assert!(
            state
                .poll(Some(ClipboardItem::new_string("secret".into())), now)
                .is_none()
        );
        assert!(!state.active());
    }

    #[gpui::test]
    fn matching_metadata_does_not_authorize_restoring_over_changed_or_empty_text(
        cx: &mut gpui::TestAppContext,
    ) {
        let now = cx.background_executor.now();
        for (original, current) in [("secret", "replacement"), ("", "")] {
            let mut state = ClipboardState::default();
            let item = state.copy(original.into(), "A".into(), None, now);
            let changed = ClipboardItem::new_string_with_metadata(
                current.into(),
                item.metadata().unwrap().clone(),
            );
            assert!(state.poll(Some(changed), now).is_none());
            assert!(!state.active());
        }
    }

    #[gpui::test]
    fn invalid_or_overflowing_timeouts_fall_back_and_zero_expires_now(
        cx: &mut gpui::TestAppContext,
    ) {
        let now = cx.background_executor.now();
        for value in [None, Some("invalid"), Some("18446744073709551615")] {
            assert_eq!(
                clipboard_deadline(now, value),
                now + DEFAULT_CLIPBOARD_DURATION
            );
        }
        assert_eq!(clipboard_deadline(now, Some("0")), now);
    }
}
