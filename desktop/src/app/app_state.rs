use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SidebarRow {
    Folder {
        path: String,
        depth: usize,
        count: usize,
    },
    Entry {
        index: usize,
        depth: usize,
    },
}

#[derive(Default)]
pub(super) struct TextInputState {
    pub(super) selection: Range<usize>,
    pub(super) anchor: Option<usize>,
    pub(super) cursor: usize,
    pub(super) marked: Option<Range<usize>>,
    pub(super) bounds: Option<Bounds<gpui::Pixels>>,
}

impl TextInputState {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn select_all(&mut self, len: usize) {
        self.selection = 0..len;
        self.anchor = Some(0);
        self.cursor = len;
    }

    pub(super) fn set_cursor(&mut self, byte: usize) {
        self.selection = byte..byte;
        self.anchor = None;
        self.cursor = byte;
    }

    pub(super) fn move_to_end(&mut self, len: usize) {
        self.set_cursor(len);
        self.marked = None;
        self.bounds = None;
    }
}
pub(super) struct OnboardingState {
    pub(super) path: PathBuf,
    pub(super) preview: bool,
    pub(super) pending: Option<Receiver<OnboardingResult>>,
    pub(super) recipient_pending:
        Option<Receiver<Vec<crate::recipient_suggestion::RecipientChoice>>>,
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
            pending: None,
            recipient_pending: None,
            recipient_choices: Vec::new(),
            recipient_picker_open: false,
            recipient_picker_bounds: None,
            recipient_edited: false,
        }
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
    pub(super) source: Entry,
    pub(super) folders: Vec<String>,
    pub(super) selected_folder: Option<String>,
    pub(super) scroll: UniformListScrollHandle,
    pub(super) pending: Option<PendingMove>,
}

impl MoveDialogState {
    pub(super) fn new(source: Entry, folders: Vec<String>) -> Self {
        let selected_folder = source.folder().to_owned();
        Self {
            source,
            folders,
            selected_folder: Some(selected_folder),
            scroll: UniformListScrollHandle::new(),
            pending: None,
        }
    }
}
pub(crate) struct StoreChangeSnapshot {
    pub(crate) entries: Vec<Entry>,
    pub(crate) selected_revision: Option<(Entry, Option<EntryRevision>)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NotificationKind {
    Info,
    Error,
}
pub(super) struct TransientNotification {
    pub(super) message: String,
    pub(super) kind: NotificationKind,
    pub(super) expires_at: Instant,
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

#[derive(Default)]
pub(super) struct GpgCardWatcherState {
    pub(super) watcher: Option<CardWatcher>,
    pub(super) supported: Option<bool>,
    pub(super) retry_at: Option<Instant>,
}

#[derive(Default)]
pub(super) struct YubiKeyUsbWatcherState {
    pub(super) watcher: Option<UsbCardWatcher>,
    pub(super) retry_at: Option<Instant>,
    pub(super) present: Option<bool>,
    pub(super) last_scan: Option<Instant>,
}

#[derive(Default)]
pub(super) struct GpgCardProbeState {
    pub(super) check: Option<CardProbe<CardProbeResult>>,
    pub(super) last_checked: Option<Instant>,
    pub(super) retry_at: Option<Instant>,
    pub(super) detail_retry_at: Option<Instant>,
    pub(super) refresh_pending: bool,
}

#[derive(Default)]
pub(super) struct YubiKeyInfoProbeState {
    pub(super) check: Option<CardProbe<YubiKeyInfo>>,
}

#[derive(Default)]
pub(super) struct CardProbeState {
    pub(super) gpg: GpgCardProbeState,
    pub(super) yubikey: YubiKeyInfoProbeState,
    pub(super) polling_paused: bool,
}

impl CardProbeState {
    pub(super) fn running(&self) -> bool {
        self.gpg.check.is_some() || self.yubikey.check.is_some()
    }
}

pub(super) struct CardStatusState {
    pub(super) history: VecDeque<CardRecord>,
    pub(super) last_observation: Option<Instant>,
    pub(super) connection: CardConnection,
    pub(super) details: Option<CardDetails>,
}

impl Default for CardStatusState {
    fn default() -> Self {
        Self {
            history: VecDeque::new(),
            last_observation: None,
            connection: CardConnection::Checking,
            details: None,
        }
    }
}

#[derive(Default)]
pub(super) struct YubiKeyStatusState {
    pub(super) info: Option<YubiKeyInfo>,
    pub(super) usb_reader: Option<UsbReaderDetails>,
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
    pub(super) list_scroll: UniformListScrollHandle,
    pub(super) sidebar_scroll: sidebar_scroll::SidebarScroll,
    pub(super) query: String,
    pub(super) selection: Range<usize>,
    pub(super) marked: Option<Range<usize>>,
    pub(super) input_bounds: Option<Bounds<gpui::Pixels>>,
    pub(super) focus: FocusHandle,
    pub(super) search_focus: FocusHandle,
    pub(super) composer_content_focus: FocusHandle,
    pub(super) custom_entry_name_focus: FocusHandle,
    // Store loading, process configuration, and lifecycle.
    pub(super) composer_content: Zeroizing<String>,
    pub(super) composer_input: TextInputState,
    pub(super) composer_editor_layout: Option<entry_editor::TextLayout>,
    pub(super) active: bool,
    pub(super) store: Option<Store>,
    pub(super) path: Option<PathBuf>,
    pub(super) gpg: PathBuf,
    pub(super) demo: bool,
    pub(super) demo_empty_store: bool,
    pub(super) onboarding_demo: bool,
    pub(super) preview_store_load: bool,
    pub(super) loading_demo: bool,
    pub(super) load: Option<Receiver<LoadedStore>>,
    pub(super) store_changes: StoreChangeState,
    pub(super) store_picker_open: bool,
    pub(super) persist_path_on_open: Option<PathBuf>,
    pub(super) onboarding: Option<OnboardingState>,
    pub(super) reveal: Option<(RevealRequest, Receiver<VersionedSecretResult>)>,
    pub(super) qr: QrState,
    pub(super) copy_pending: Option<PendingCopy>,
    pub(super) clipboard: ClipboardState,
    pub(super) clipboard_seconds: Option<u64>,
    pub(super) generation_words: usize,
    pub(super) composer_mode: ComposerMode,
    pub(super) generation_digits: bool,
    pub(super) generation_separators: bool,
    pub(super) composer_slider_bounds: Option<Bounds<gpui::Pixels>>,
    // Composer and custom-entry editing.
    pub(super) custom_entry_name: String,
    pub(super) custom_entry_name_input: TextInputState,
    pub(super) navigation: Navigation,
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
    // Entry editing, reveal metadata, and transient UI notifications.
    pub(super) entry_edit: EntryEditState,
    pub(super) revealed_revision: Option<EntryRevision>,
    pub(super) notification: Option<TransientNotification>,
    pub(super) seconds: u64,
    pub(super) last_operation_status: Option<OperationStatus>,
}

impl AppState {
    pub(super) fn foreground_crypto_active(&self) -> bool {
        self.reveal.is_some()
            || self.copy_pending.is_some()
            || self.saving.is_some()
            || self
                .move_dialog
                .as_ref()
                .is_some_and(|dialog| dialog.pending.is_some())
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
                    .map(|copy| copy.progress.snapshot())
            })
            .or_else(|| self.saving.as_ref().map(|save| save.progress.snapshot()))
            .or_else(|| {
                self.move_dialog
                    .as_ref()
                    .and_then(|dialog| dialog.pending.as_ref())
                    .map(|pending| pending.progress.snapshot())
            })
    }

    pub(super) fn clear_delete_confirmation(&mut self) {
        if self
            .pending_confirmation
            .as_ref()
            .is_some_and(|confirmation| matches!(confirmation, PendingConfirmation::Delete(_)))
        {
            self.pending_confirmation = None;
        }
    }

    pub(super) fn new(
        options: Options,
        window: &Window,
        focus: FocusHandle,
        search_focus: FocusHandle,
        composer_content_focus: FocusHandle,
        custom_entry_name_focus: FocusHandle,
    ) -> Self {
        Self {
            theme: Theme::load_user(),
            session: Session::default(),
            entries: Vec::new(),
            filtered: Vec::new(),
            sidebar_rows: Vec::new(),
            sidebar_cursor: 0,
            expanded_folders: HashSet::new(),
            list_scroll: UniformListScrollHandle::new(),
            sidebar_scroll: sidebar_scroll::SidebarScroll::default(),
            query: String::new(),
            selection: 0..0,
            marked: None,
            input_bounds: None,
            focus,
            search_focus,
            composer_content_focus,
            custom_entry_name_focus,
            composer_content: Zeroizing::new(String::new()),
            composer_input: TextInputState::default(),
            composer_editor_layout: None,
            active: window.is_window_active(),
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
            persist_path_on_open: None,
            onboarding: None,
            reveal: None,
            copy_pending: None,
            qr: QrState::Hidden,
            clipboard: ClipboardState::default(),
            clipboard_seconds: None,
            generation_words: 3,
            composer_mode: ComposerMode::New,
            generation_digits: true,
            generation_separators: true,
            composer_slider_bounds: None,
            custom_entry_name: String::new(),
            custom_entry_name_input: TextInputState::default(),
            navigation: Navigation::default(),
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
            entry_edit: EntryEditState::default(),
            revealed_revision: None,
            notification: None,
            seconds: 0,
            last_operation_status: None,
        }
    }
}
