use super::*;
use gpui_pass_core::UnlockPolicy;

// Pinentry may still own focus when GnuPG finishes. Never bank a successful
// verification for a later visit to the window.
const FOCUS_RETURN_GRACE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) enum LockState {
    #[default]
    Open,
    Locked,
    Checking(UnlockRequest),
    Failed(Error),
}

pub(super) struct UnlockRequest {
    cancel: Cancellation,
    result: Receiver<Result<Instant, Error>>,
}

impl Drop for UnlockRequest {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

pub(super) struct AppLock {
    pub state: LockState,
    pub policy: Option<Result<Arc<UnlockPolicy>, Error>>,
    pub idle_timeout: Option<Duration>,
    pub last_input: Instant,
    pub generation: u64,
}

impl AppLock {
    pub fn new(now: Instant) -> Self {
        let idle_timeout = std::env::var("GPUI_PASS_LOCK_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .filter(|seconds| *seconds > 0)
            .map(Duration::from_secs);
        Self {
            state: LockState::Open,
            policy: None,
            idle_timeout,
            last_input: now,
            generation: 0,
        }
    }

    pub fn locked(&self) -> bool {
        !matches!(self.state, LockState::Open)
    }

    pub fn checking(&self) -> bool {
        matches!(self.state, LockState::Checking(_))
    }

    pub fn expired(&self, now: Instant) -> bool {
        self.idle_timeout
            .is_some_and(|timeout| now.saturating_duration_since(self.last_input) >= timeout)
    }
}

impl PassApp {
    pub(super) fn record_activity(&mut self, cx: &mut Context<Self>) {
        if self.state.lock.locked() {
            return;
        }
        let now = cx.background_executor().now();
        if self.can_lock() && self.state.lock.expired(now) {
            self.lock(cx);
            cx.stop_propagation();
        } else {
            self.state.lock.last_input = now;
        }
    }

    pub(super) fn can_lock(&self) -> bool {
        self.state.onboarding.is_none() && (self.state.demo || self.state.store.is_some())
    }

    pub(super) fn lock(&mut self, cx: &mut Context<Self>) {
        if !self.can_lock() || self.state.lock.locked() {
            return;
        }
        self.state.lock.state = LockState::Locked;
        self.state.lock.generation = self.state.lock.generation.wrapping_add(1);
        self.state.session.select(None);
        self.state.reveal = None;
        self.state.revealed_revision = None;
        self.state.copy_pending = None;
        self.state.saving = None;
        self.state.move_dialog = None;
        self.state.pending_confirmation = None;
        self.state.entry_edit = Default::default();
        self.state.device_verification.invalidate();
        self.state.verification_notification_until = None;
        self.state.last_operation_status = None;
        self.state.navigation = Navigation::default();
        self.clear_create_entry();
        self.clear_message();
        self.state.query.zeroize();
        self.state.selection = 0..0;
        self.state.marked = None;
        self.state.input_bounds = None;
        self.state.search_terms.clear();
        self.state.search_collapsed.clear();
        self.state.sidebar_scroll.cancel();
        self.state.sidebar_rows.clear();
        self.state.filtered.clear();
        self.state.entries.clear();
        self.state.expanded_folders.clear();
        self.state.store_changes.reset();
        self.state.clipboard_seconds = None;
        if self.state.active && self.state.clipboard.active() {
            self.restore_pass_clipboard(cx);
        }
        cx.notify();
    }

    pub(super) fn unlock(&mut self, cx: &mut Context<Self>) {
        if !self.state.lock.locked() || self.state.lock.checking() || !self.state.active {
            return;
        }
        if self.state.demo {
            self.finish_unlock(cx);
            return;
        }
        let Some(Ok(policy)) = &self.state.lock.policy else {
            return;
        };
        let policy = Arc::clone(policy);
        let executable = self.state.gpg.clone();
        let cancel = Cancellation::default();
        let worker_cancel = cancel.clone();
        let (sender, result) = mpsc::sync_channel(1);
        self.state.lock.state = LockState::Checking(UnlockRequest { cancel, result });
        std::thread::spawn(move || {
            let verified =
                Gpg::new(executable).and_then(|gpg| gpg.verify_access(&policy, &worker_cancel));
            let _ = sender.send(verified.map(|()| Instant::now()));
        });
        cx.notify();
    }

    pub(super) fn cancel_unlock(&mut self, cx: &mut Context<Self>) {
        if self.state.lock.checking() {
            self.state.lock.state = LockState::Locked;
            cx.notify();
        }
    }

    fn finish_unlock(&mut self, cx: &mut Context<Self>) {
        self.state.lock.state = LockState::Open;
        self.state.lock.last_input = cx.background_executor().now();
        self.refresh(cx);
    }

    pub(super) fn poll_lock(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.state.lock.locked()
            && self.can_lock()
            && self.state.lock.expired(cx.background_executor().now())
        {
            self.lock(cx);
        }
        if !self.state.lock.locked() {
            return false;
        }
        // Wayland can deny clipboard access until the window regains focus.
        if self.state.active && self.state.clipboard.active() {
            self.restore_pass_clipboard(cx);
        }
        if self.state.active
            && let LockState::Checking(request) = &self.state.lock.state
        {
            match request.result.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(Ok(verified_at)) if verified_at.elapsed() <= FOCUS_RETURN_GRACE => {
                    self.finish_unlock(cx);
                }
                Ok(Ok(_)) => self.state.lock.state = LockState::Locked,
                Ok(Err(error)) => self.state.lock.state = LockState::Failed(error),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.state.lock.state = LockState::Failed(Error::DecryptionFailed)
                }
            }
            cx.notify();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn unlock_requires_recent_success_and_returning_focus(cx: &mut gpui::TestAppContext) {
        let options = Options {
            store: None,
            gpg: PathBuf::from("/nonexistent/gpg"),
            demo: true,
            loading_demo: false,
            onboarding_demo: false,
        };
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| PassApp::new(options, window, cx))
            })
            .unwrap()
        });
        window
            .update(cx, |app, _, cx| {
                app.lock(cx);
                let complete = |app: &mut PassApp, outcome| {
                    let (sender, result) = mpsc::sync_channel(1);
                    app.state.lock.state = LockState::Checking(UnlockRequest {
                        cancel: Cancellation::default(),
                        result,
                    });
                    app.state.active = false;
                    sender.send(outcome).unwrap();
                };

                complete(
                    app,
                    Ok(Instant::now() - FOCUS_RETURN_GRACE - Duration::from_secs(1)),
                );
                app.state.active = true;
                app.tick(cx);
                assert!(matches!(app.state.lock.state, LockState::Locked));

                complete(app, Err(Error::DecryptionFailed));
                app.state.active = true;
                app.tick(cx);
                assert!(matches!(app.state.lock.state, LockState::Failed(_)));

                complete(app, Ok(Instant::now()));
                app.cancel_unlock(cx);
                app.state.active = true;
                app.tick(cx);
                assert_eq!(app.active_screen(), Screen::Locked);

                complete(app, Ok(Instant::now()));
                app.tick(cx);
                assert!(app.state.entries.is_empty());
                assert_eq!(app.active_screen(), Screen::Locked);
                app.state.active = true;
                app.tick(cx);
                assert_eq!(app.active_screen(), Screen::Entries);
                assert!(!app.state.entries.is_empty());
            })
            .unwrap();
    }
}
