use super::*;
use crate::text_input_state::{SingleLineLayout, TextInputState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SidebarRow {
    Folder {
        path: String,
        depth: usize,
        count: usize,
        first_entry: usize,
    },
    Entry {
        index: usize,
        depth: usize,
    },
}

#[derive(Default)]
pub(super) struct OnboardingState {
    pub(super) path: PathBuf,
    pub(super) preview: bool,
    pub(super) pending: Option<Receiver<OnboardingResult>>,
    pub(super) recipient_pending: Option<RecipientDiscovery>,
    pub(super) recipient_choices: Vec<crate::recipient_suggestion::RecipientChoice>,
    pub(super) recipient_picker_open: bool,
    pub(super) recipient_picker_bounds: Option<Bounds<gpui::Pixels>>,
    pub(super) recipient_edited: bool,
}

impl OnboardingState {
    pub(super) fn new(path: PathBuf, preview: bool) -> Self {
        Self {
            path,
            preview,
            ..Self::default()
        }
    }
}

pub(super) struct RecipientDiscovery {
    pub(super) cancellation: Cancellation,
    pub(super) _task: gpui::Task<()>,
}

impl Drop for RecipientDiscovery {
    fn drop(&mut self) {
        // Dropping the GPUI task alone cannot interrupt a running GPG process.
        self.cancellation.cancel();
    }
}

#[derive(Default)]
pub(super) struct EntryEditState {
    pub(super) editing: bool,
    pub(super) conflict: bool,
    pub(super) revision: Option<EntryRevision>,
}

pub(super) enum PendingConfirmation {
    Delete(Entry),
    Overwrite(OverwriteConfirmation),
}

pub(super) struct MoveDialogState {
    pub(super) kind: EntryTransfer,
    pub(super) source: Entry,
    pub(super) folders: Vec<String>,
    pub(super) scroll: UniformListScrollHandle,
    pub(super) pending: Option<PendingMove>,
}

impl MoveDialogState {
    pub(super) fn new(kind: EntryTransfer, source: Entry, folders: Vec<String>) -> Self {
        Self {
            kind,
            source,
            folders,
            scroll: UniformListScrollHandle::new(),
            pending: None,
        }
    }
}

pub(crate) struct StoreChangeSnapshot {
    pub(crate) entries: Vec<Entry>,
    pub(crate) selected_revision: Option<(Entry, Option<EntryRevision>)>,
}

pub(crate) struct StoreChangeWatcher {
    pub(crate) _watcher: notify::RecommendedWatcher,
    pub(crate) events: Receiver<()>,
    pub(crate) failed: Arc<std::sync::atomic::AtomicBool>,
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NotificationKind {
    Info,
    Error,
}

pub(super) struct TransientNotification {
    pub(super) message: SharedString,
    pub(super) kind: NotificationKind,
    pub(super) expires_at: Instant,
}

pub(crate) struct AppState {
    // Store and entry browsing.
    pub(super) theme: Theme,
    pub(super) session: Session,
    pub(super) entries: Vec<Entry>,
    pub(super) filtered: Vec<usize>,
    pub(super) sidebar_rows: Vec<SidebarRow>,
    pub(super) sidebar_cursor: usize,
    pub(super) expanded_folders: HashSet<String>,
    pub(super) search_collapsed: HashSet<String>,
    pub(super) search_terms: Vec<String>,
    pub(super) list_scroll: UniformListScrollHandle,
    pub(super) query: String,
    pub(super) selection: Range<usize>,
    pub(super) marked: Option<Range<usize>>,
    pub(super) search_layout: Option<SingleLineLayout>,
    pub(super) focus: FocusHandle,
    pub(super) keyboard: keyboard::Keyboard,
    pub(super) search_focus: FocusHandle,
    pub(super) composer_content_focus: FocusHandle,
    pub(super) custom_entry_name_focus: FocusHandle,

    // Store loading, process configuration, and lifecycle.
    pub(super) active: bool,
    pub(super) lock: AppLock,
    pub(super) store: Option<Store>,
    pub(super) path: Option<PathBuf>,
    pub(super) gpg: PathBuf,
    pub(super) demo: bool,
    pub(super) demo_empty_store: bool,
    pub(super) onboarding_demo: bool,
    pub(super) preview_store_load: bool,
    pub(super) loading_demo: bool,
    pub(super) load: Option<gpui::Task<()>>,
    pub(super) store_changes: StoreChangeState,
    pub(super) store_picker_open: bool,
    pub(super) onboarding: Option<OnboardingState>,

    // Entry access and clipboard.
    pub(super) reveal: Option<(RevealRequest, Receiver<VersionedSecretResult>)>,
    pub(super) qr: QrState,
    pub(super) copy_pending: Option<PendingCopy>,
    pub(super) clipboard: ClipboardState,
    pub(super) clipboard_seconds: Option<u64>,
    pub(super) revealed_revision: Option<EntryRevision>,
    pub(super) seconds: u64,

    // Composer and entry editing.
    pub(super) composer_content: Zeroizing<String>,
    pub(super) composer_input: TextInputState,
    pub(super) composer_editor_layout: Option<entry_editor::TextLayout>,
    pub(super) generation_words: usize,
    pub(super) composer_mode: ComposerMode,
    pub(super) generation_digits: bool,
    pub(super) generation_separators: bool,
    pub(super) composer_slider_bounds: Option<Bounds<gpui::Pixels>>,
    pub(super) custom_entry_name: String,
    pub(super) custom_entry_name_input: TextInputState,
    pub(super) entry_edit: EntryEditState,
    pub(super) pending_confirmation: Option<PendingConfirmation>,
    pub(super) move_dialog: Option<MoveDialogState>,
    pub(super) saving: Option<PendingSave>,

    // Hardware detection and device verification.
    pub(super) card_status: CardStatusState,
    pub(super) yubikey_status: YubiKeyStatusState,
    pub(super) card_probe_state: CardProbeState,
    pub(super) card_refresh: CardRefresh,
    pub(super) device_verification: DeviceVerification,
    pub(super) verification_state_seen: VerificationState,
    pub(super) verification_notification_until: Option<Instant>,
    pub(super) gpg_card_watcher: GpgCardWatcherState,
    pub(super) yubikey_usb_watcher: YubiKeyUsbWatcherState,

    // Navigation and feedback.
    pub(super) navigation: Navigation,
    pub(super) notification: Option<TransientNotification>,
    pub(super) last_operation_status: Option<OperationStatus>,
}

impl AppState {
    pub(super) fn composer_secret(&self) -> Result<Secret, Error> {
        Secret::from_bytes(Zeroizing::new(self.composer_content.as_bytes().to_vec()))
    }

    pub(super) fn pending_move(&self) -> Option<&PendingMove> {
        self.move_dialog.as_ref()?.pending.as_ref()
    }

    pub(super) fn foreground_crypto_active(&self) -> bool {
        self.lock.checking()
            || self.reveal.is_some()
            || self.copy_pending.is_some()
            || self.saving.is_some()
            || self.pending_move().is_some()
    }

    pub(super) fn foreground_card_active(&self) -> bool {
        self.foreground_crypto_active() || self.device_verification.running()
    }

    pub(super) fn operation_status(&self) -> Option<OperationStatus> {
        self.session
            .pending_status()
            .or_else(|| {
                self.copy_pending
                    .as_ref()
                    .map(|copy| copy.worker.progress.snapshot())
            })
            .or_else(|| {
                self.saving
                    .as_ref()
                    .map(|save| save.worker.progress.snapshot())
            })
            .or_else(|| {
                self.pending_move()
                    .map(|pending| pending.worker.progress.snapshot())
            })
    }

    pub(super) fn clear_delete_confirmation(&mut self) {
        if let Some(PendingConfirmation::Delete(_)) = &self.pending_confirmation {
            self.pending_confirmation = None;
        }
    }

    pub(super) fn new(options: Options, window: &Window, cx: &App) -> Self {
        Self {
            theme: Theme::load_user(),
            session: Session::default(),
            entries: Vec::new(),
            filtered: Vec::new(),
            sidebar_rows: Vec::new(),
            sidebar_cursor: 0,
            expanded_folders: HashSet::new(),
            search_collapsed: HashSet::new(),
            search_terms: Vec::new(),
            list_scroll: UniformListScrollHandle::new(),
            query: String::new(),
            selection: 0..0,
            marked: None,
            search_layout: None,
            focus: cx.focus_handle(),
            keyboard: keyboard::Keyboard::new(cx),
            search_focus: cx.focus_handle().tab_stop(true),
            composer_content_focus: cx.focus_handle().tab_stop(true),
            custom_entry_name_focus: cx.focus_handle().tab_stop(true),
            active: window.is_window_active(),
            lock: AppLock::new(cx.background_executor().now()),
            store: None,
            path: options.store,
            gpg: options.gpg,
            demo: options.demo,
            demo_empty_store: false,
            onboarding_demo: options.onboarding_demo,
            loading_demo: options.loading_demo,
            preview_store_load: false,
            load: None,
            store_changes: StoreChangeState::default(),
            store_picker_open: false,
            onboarding: None,
            reveal: None,
            copy_pending: None,
            qr: QrState::Hidden,
            clipboard: ClipboardState::default(),
            clipboard_seconds: None,
            revealed_revision: None,
            seconds: 0,
            composer_content: Zeroizing::new(String::new()),
            composer_input: TextInputState::default(),
            composer_editor_layout: None,
            generation_words: 3,
            composer_mode: ComposerMode::default(),
            generation_digits: true,
            generation_separators: true,
            composer_slider_bounds: None,
            custom_entry_name: String::new(),
            custom_entry_name_input: TextInputState::default(),
            entry_edit: EntryEditState::default(),
            pending_confirmation: None,
            move_dialog: None,
            saving: None,
            card_status: CardStatusState::default(),
            yubikey_status: YubiKeyStatusState::default(),
            card_probe_state: CardProbeState::default(),
            card_refresh: CardRefresh::default(),
            device_verification: DeviceVerification::default(),
            verification_state_seen: VerificationState::Idle,
            verification_notification_until: None,
            gpg_card_watcher: GpgCardWatcherState::default(),
            yubikey_usb_watcher: YubiKeyUsbWatcherState::default(),
            navigation: Navigation::default(),
            notification: None,
            last_operation_status: None,
        }
    }
}
