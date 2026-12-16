#![forbid(unsafe_code)]

#[path = "security/device_verification.rs"]
mod device_verification;
use device_verification::{DeviceVerification, State as VerificationState};

#[path = "system/diagnostics.rs"]
mod diagnostics;
use diagnostics::trace;
#[path = "system/store_config.rs"]
mod store_config;

#[path = "security/card_refresh.rs"]
mod card_refresh;
use card_refresh::{CardProbe, CardRefresh, ProbeResult};

#[path = "app/navigation.rs"]
mod navigation;
use navigation::{Navigation, Page};

#[path = "system/clipboard.rs"]
mod clipboard;
#[path = "system/process_output.rs"]
mod process_output;
use clipboard::ClipboardState;

#[path = "app/app_actions.rs"]
mod app_actions;
#[path = "app/app_lifecycle.rs"]
mod app_lifecycle;
#[path = "app/app_state.rs"]
mod app_state;
#[path = "views/app_view.rs"]
mod app_view;
#[path = "ui/brand.rs"]
mod brand;
#[path = "security/card_detection.rs"]
mod card_detection;
#[path = "views/card_status_view.rs"]
mod card_status_view;
#[path = "views/composer_controls_view.rs"]
mod composer_controls_view;
#[path = "views/composer_mode.rs"]
mod composer_mode;
#[path = "app/composer_operations.rs"]
mod composer_operations;
#[path = "views/composer_view.rs"]
mod composer_view;
#[path = "views/confirmation_view.rs"]
mod confirmation_view;
#[path = "constants.rs"]
mod constants;
#[path = "input/editor_input.rs"]
mod editor_input;
#[path = "views/entry_detail_view.rs"]
mod entry_detail_view;
#[path = "input/entry_editor.rs"]
mod entry_editor;
#[path = "views/entry_list_view.rs"]
mod entry_list_view;
#[path = "app/entry_operations.rs"]
mod entry_operations;
#[path = "views/footer_view.rs"]
mod footer_view;
#[path = "ui/i18n.rs"]
mod i18n;
#[path = "ui/loading_spinner.rs"]
mod loading_spinner;
#[path = "views/move_entry_view.rs"]
mod move_entry_view;
#[path = "app/move_operations.rs"]
mod move_operations;
#[path = "app/onboarding_operations.rs"]
mod onboarding_operations;
#[path = "views/onboarding_view.rs"]
mod onboarding_view;
#[path = "qr_code.rs"]
mod qr_code;
#[path = "views/qr_code_view.rs"]
mod qr_code_view;
#[path = "app/qr_operations.rs"]
mod qr_operations;
#[path = "security/recipient_suggestion.rs"]
mod recipient_suggestion;
#[path = "input/search.rs"]
mod search;
#[path = "ui/sidebar_scroll.rs"]
mod sidebar_scroll;
#[path = "input/text_input_ime.rs"]
mod text_input_ime;
#[path = "input/text_input_views.rs"]
mod text_input_views;
#[path = "ui/theme.rs"]
mod theme;
#[path = "views/titlebar_view.rs"]
mod titlebar_view;
#[path = "ui/window_control_glyph.rs"]
mod window_control_glyph;
use app_state::{
    AppState, MoveDialogState, NotificationKind, PendingConfirmation, SidebarRow,
    StoreChangeSnapshot, StoreChangeWatcher, TransientNotification,
};
use card_detection::{
    CardConnection, CardDetails, CardProbeResult, CardRecord, CardWatcher, UsbCardWatcher,
    UsbReaderDetails, YubiKeyInfo,
};
use composer_mode::{ComposerMode, OverwriteConfirmation};
use fluent_bundle::FluentArgs;
use gpui::{
    App, Application, Bounds, Context, CursorStyle, Div, FocusHandle, FontWeight, Image,
    ImageFormat, KeyBinding, ResizeEdge, ScrollStrategy, SharedString, Subscription,
    TitlebarOptions, UniformListScrollHandle, Window, WindowBounds, WindowOptions, actions, canvas,
    div, img, prelude::*, px, rgb, size, uniform_list,
};
use gpui_pass_core::{
    Cancellation, CardEvent, CardObservation, ENTRY_SUFFIX, Entry, EntryRevision, Error,
    GeneratorOptions, Gpg, MAX_MEMORABLE_WORDS, MIN_MEMORABLE_WORDS, OperationProgress,
    OperationStatus, RevealRequest, Secret, Session, Store, configured_signing_keys,
    generate_memorable_password, generate_pass_default_password, harden_process,
};
use loading_spinner::loading_spinner;
use qr_code::{QrCodeError, QrCodeImage};
use qr_operations::QrState;
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashSet, VecDeque},
    io::{BufRead, BufReader},
    ops::Range,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc, LazyLock, Mutex,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};
use theme::Theme;
use window_control_glyph::window_control_glyph;
use zeroize::{Zeroize, Zeroizing};

struct Options {
    store: Option<PathBuf>,
    gpg: PathBuf,
    demo: bool,
    loading_demo: bool,
    onboarding_demo: bool,
}

impl Options {
    fn parse() -> Result<Option<Self>, String> {
        let mut options = Self {
            store: None,
            gpg: PathBuf::from("/usr/bin/gpg"),
            demo: false,
            loading_demo: false,
            onboarding_demo: false,
        };
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--demo") => options.demo = true,
                Some("--loading-demo") => options.loading_demo = true,
                Some("--onboarding-demo") => options.onboarding_demo = true,
                Some("--store") => {
                    options.store = Some(args.next().ok_or("--store requires a directory")?.into())
                }
                Some("--gpg") => {
                    options.gpg = args
                        .next()
                        .ok_or("--gpg requires an absolute executable path")?
                        .into()
                }
                Some("--help" | "-h") => {
                    println!(
                        "gpui-pass [--store DIRECTORY] [--gpg /absolute/path/to/gpg] [--demo | --loading-demo | --onboarding-demo]\n\nBrowse and create encrypted entries in a pass store. Defaults to PASSWORD_STORE_DIR or ~/.password-store.\n--demo uses fictional entries in memory and never opens a password store.\n--loading-demo holds the UI on its loading spinner without opening a password store.\n--onboarding-demo previews setup with fictional selectable GPG keys; it does not write files or invoke GnuPG."
                    );
                    return Ok(None);
                }
                _ => return Err("Unknown argument. Use --help for usage.".into()),
            }
        }
        if options.demo && (options.store.is_some() || options.onboarding_demo) {
            return Err("Use --demo, --store, or --onboarding-demo separately.".into());
        }
        if options.loading_demo
            && (options.demo || options.store.is_some() || options.onboarding_demo)
        {
            return Err("--loading-demo cannot be combined with another mode.".into());
        }
        Ok(Some(options))
    }
}

type LoadedStore = Result<(Store, Vec<Entry>), Error>;
type OnboardingResult = Result<(), Error>;

type VersionedSecretResult = Result<(Secret, Option<EntryRevision>), Error>;
type SaveResult = Result<(Entry, Option<Secret>), Error>;
type MoveResult = Result<bool, Error>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveKind {
    Edit,
    Create { pass_default: bool },
    Replace { pass_default: bool },
}

impl SaveKind {
    fn generates_password(self) -> bool {
        match self {
            Self::Edit => false,
            Self::Create { pass_default } | Self::Replace { pass_default } => pass_default,
        }
    }
}

struct PendingSave {
    kind: SaveKind,
    close_composer: bool,
    cancellation: Cancellation,
    progress: OperationProgress,
    receiver: Receiver<SaveResult>,
}

impl PendingSave {
    fn start(
        kind: SaveKind,
        status: OperationStatus,
        work: impl FnOnce(&Cancellation, &OperationProgress) -> SaveResult + Send + 'static,
    ) -> Self {
        let cancellation = Cancellation::default();
        let progress = OperationProgress::new(status);
        let worker_cancel = cancellation.clone();
        let worker_progress = progress.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = sender.send(work(&worker_cancel, &worker_progress));
        });
        Self {
            kind,
            close_composer: false,
            cancellation,
            progress,
            receiver,
        }
    }
}

impl Drop for PendingSave {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}
struct PendingMove {
    source: Entry,
    destination: Entry,
    cancellation: Cancellation,
    progress: OperationProgress,
    receiver: Receiver<MoveResult>,
}

impl PendingMove {
    fn start(
        source: Entry,
        destination: Entry,
        status: OperationStatus,
        work: impl FnOnce(&Cancellation, &OperationProgress) -> MoveResult + Send + 'static,
    ) -> Self {
        let cancellation = Cancellation::default();
        let progress = OperationProgress::new(status);
        let worker_cancel = cancellation.clone();
        let worker_progress = progress.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = sender.send(work(&worker_cancel, &worker_progress));
        });
        Self {
            source,
            destination,
            cancellation,
            progress,
            receiver,
        }
    }
}

impl Drop for PendingMove {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}

struct PendingCopy {
    entry: Entry,
    progress: OperationProgress,
    cancellation: Cancellation,
    receiver: Receiver<Result<Secret, Error>>,
}

impl Drop for PendingCopy {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Screen {
    Entries,
    CardStatus,
    Composer,
    MoveEntry,
    QrCode,
    Confirmation,
    Onboarding,
}
pub(crate) struct PassApp {
    pub(crate) state: AppState,
    _activation: Subscription,
}

impl PassApp {
    pub(crate) fn text_editor_active(&self) -> bool {
        self.state.entry_edit.editing || self.state.navigation.composer_open()
    }
}

pub fn run() {
    let mut options = match Options::parse() {
        Ok(Some(options)) => options,
        Ok(None) => return,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    if !options.demo && !options.loading_demo {
        options.store = match store_config::resolve_store_path(options.store.take()) {
            Ok(path) => path,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        };
    }
    if harden_process().is_err() {
        eprintln!("Could not disable process dumps; refusing to open the password client.");
        std::process::exit(1);
    }
    diagnostics::init();
    Application::new().run(move |cx: &mut App| {
        cx.text_system()
            .add_fonts(vec![Cow::Borrowed(
                include_bytes!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../assets/fonts/InterVariable.ttf"
                ))
                .as_slice(),
            )])
            .expect("load bundled Inter font");
        app_actions::bind_keys(cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1120.), px(780.)), cx);
        if cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(940.), px(640.))),
                    is_resizable: true,
                    titlebar: Some(TitlebarOptions {
                        title: Some(SharedString::from("pass — Password store")),
                        ..Default::default()
                    }),
                    app_id: Some("dev.gpui-pass".into()),
                    ..Default::default()
                },
                move |window, cx| {
                    if let Some(gpu) = window.gpu_specs() {
                        trace!(
                            "renderer.start device={} software={} debug_build={}",
                            gpu.device_name,
                            gpu.is_software_emulated,
                            cfg!(debug_assertions)
                        );
                    }
                    cx.new(|cx| PassApp::new(options, window, cx))
                },
            )
            .is_err()
        {
            eprintln!("Could not open a GPUI window. Check your display and Vulkan driver.");
            cx.quit();
        }
        cx.activate(true);
    });
}

#[cfg(test)]
mod card_detection_tests {
    use super::card_detection::{
        ParsedCardStatus, check_card_status, parse_card_status, update_yubikey_usb_presence,
    };
    use super::*;

    #[test]
    fn dropping_a_copy_request_cancels_its_worker() {
        let cancellation = Cancellation::default();
        let (_, receiver) = mpsc::sync_channel(1);
        let pending = PendingCopy {
            entry: Entry::from_relative_file("test.gpg").unwrap(),
            progress: OperationProgress::new(OperationStatus::working(
                "status-copying-entry",
                "status-follow-prompt-for-copy",
            )),
            cancellation: cancellation.clone(),
            receiver,
        };
        drop(pending);
        assert!(cancellation.is_cancelled());
    }

    #[test]
    fn multiple_card_records_are_not_merged() {
        let output = "Reader:First:\nversion:0304:\nvendor:0006:Yubico:\npinretry:3:0:3:\nReader:Second:\nversion:0200:\nvendor:1234:Other:\nsigcount:999:\n";
        let ParsedCardStatus::Detected(details) = parse_card_status(output) else {
            panic!("expected first card details");
        };
        assert_eq!(details.reader.as_deref(), Some("First"));
        assert_eq!(details.manufacturer.as_deref(), Some("Yubico"));
        assert_eq!(details.pin_retries, Some([3, 0, 3]));
        assert_eq!(details.signature_count, None);
    }

    #[cfg(unix)]
    #[test]
    fn status_query_detects_generic_openpgp_card_and_classifies_status_codes() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "gpui-pass-card-probe-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        let executable = root.join("gpg");
        let fixture = |body: &str| {
            fs::write(&executable, format!("#!/usr/bin/python3\nimport sys\nassert sys.argv[-2:] == ['--card-status', 'all']\n{body}\n")).unwrap();
            fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        };
        fixture(
            "print('Reader:Fixture:\\napplication type: OpenPGP\\nversion:0304:\\nvendor:0000:Generic Card Co:')",
        );
        let result = check_card_status(&executable, 0);
        assert_eq!(result.connection, CardConnection::Connected);
        let details = result.details.unwrap();
        assert_eq!(details.reader.as_deref(), Some("Fixture"));
        assert_eq!(details.application, "OpenPGP");
        assert_eq!(details.manufacturer.as_deref(), Some("Generic Card Co"));
        fixture("sys.exit(0)");
        let result = check_card_status(&executable, 0);
        assert_eq!(result.connection, CardConnection::NotDetected);
        assert!(result.details.is_none());
        fixture("print('[GNUPG:] CARDCTRL 3', file=sys.stderr); sys.exit(0)");
        let result = check_card_status(&executable, 0);
        assert_eq!(result.connection, CardConnection::Connected);
        assert!(result.details.is_none());
        fixture("print('[GNUPG:] CARDCTRL 4', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture("print('[GNUPG:] CARDCTRL 5', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::NoReader
        );
        fixture("print('[GNUPG:] CARDCTRL 6', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture(
            "print('[GNUPG:] CARDCTRL 3', file=sys.stderr); print('[GNUPG:] CARDCTRL 5', file=sys.stderr); sys.exit(2)",
        );
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture(
            "print('[GNUPG:] CARDCTRL 5', file=sys.stderr); print('[GNUPG:] CARDCTRL 3', file=sys.stderr); sys.exit(2)",
        );
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture(
            "print('gpg: selecting card failed: No such device', file=sys.stderr); sys.exit(2)",
        );
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::NotDetected
        );
        fixture("print('gpg: OpenPGP card is locked', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Busy
        );
        fixture("print('gpg: No reader found', file=sys.stderr); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::NoReader
        );
        fixture(
            "print(\"gpg: can't connect to the agent: IPC connect call failed\", file=sys.stderr); sys.exit(2)",
        );
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fixture("sys.stderr.write('x'*100000); sys.exit(2)");
        assert_eq!(
            check_card_status(&executable, 0).connection,
            CardConnection::Unavailable
        );
        fs::remove_dir_all(root).unwrap();
    }

    fn usb_event(action: &str, vendor: &str, interfaces: &str) -> Vec<String> {
        vec![
            format!("ACTION={action}"),
            "SUBSYSTEM=usb".into(),
            "DEVTYPE=usb_device".into(),
            "DEVPATH=/devices/pci0000:00/usb3/3-2".into(),
            format!("ID_VENDOR_ID={vendor}"),
            format!("ID_USB_INTERFACES={interfaces}"),
        ]
    }

    #[test]
    fn udev_detects_insert_remove_and_reinsert() {
        let mut devices = HashSet::new();
        let inserted = usb_event("add", "1050", ":030101:0b0000:");
        // Removal events need not include vendor/interface metadata.
        let removed = usb_event("remove", "", "");
        for event in [&inserted, &removed, &inserted] {
            let expected = event != &removed;
            assert_eq!(
                update_yubikey_usb_presence(event, &mut devices),
                Some(expected)
            );
            assert_eq!(devices.len(), usize::from(expected));
        }
    }

    #[test]
    fn udev_ignores_duplicates_and_unrelated_devices() {
        let mut devices = HashSet::new();
        assert_eq!(
            update_yubikey_usb_presence(&usb_event("add", "1234", ":0b0000:"), &mut devices),
            None
        );
        assert_eq!(
            update_yubikey_usb_presence(&usb_event("add", "1050", ":030101:"), &mut devices),
            None
        );
        let inserted = usb_event("add", "1050", ":0b0000:");
        assert_eq!(
            update_yubikey_usb_presence(&inserted, &mut devices),
            Some(true)
        );
        assert_eq!(update_yubikey_usb_presence(&inserted, &mut devices), None);
        let removed = usb_event("remove", "", "");
        assert_eq!(
            update_yubikey_usb_presence(&removed, &mut devices),
            Some(false)
        );
        assert_eq!(update_yubikey_usb_presence(&removed, &mut devices), None);
    }
}
