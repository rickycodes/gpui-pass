#![forbid(unsafe_code)]

#[path = "security/device_verification.rs"]
mod device_verification;
use device_verification::{DeviceVerification, State as VerificationState};

#[path = "system/diagnostics.rs"]
mod diagnostics;
use diagnostics::trace;
#[path = "system/operation_log.rs"]
mod operation_log;
#[path = "system/store_change_state.rs"]
mod store_change_state;
#[path = "system/store_config.rs"]
mod store_config;

#[path = "security/card_refresh.rs"]
mod card_refresh;
use card_refresh::{CardProbe, CardRefresh, ProbeResult};

#[path = "app/navigation.rs"]
mod navigation;
use navigation::{EditExit, Navigation, Page};

#[cfg(test)]
#[path = "tests/app_navigation/mod.rs"]
mod app_navigation_tests;

fn layout_text(_cx: &mut App, text: impl Into<SharedString>) -> gpui::StyledText {
    let text = gpui::StyledText::new(text);
    #[cfg(test)]
    if let Some(probe) = _cx.try_global::<app_navigation_tests::TextProbe>() {
        probe.0.replace(Some(text.layout().clone()));
    }
    text
}

#[path = "system/cli.rs"]
mod cli;
#[path = "system/clipboard.rs"]
mod clipboard;
#[path = "system/pending.rs"]
mod pending;
use pending::{MoveResult, PendingCopy, PendingMove, PendingSave, SaveKind, SavedEntry, Worker};
#[path = "system/process_output.rs"]
mod process_output;
use clipboard::ClipboardState;

#[path = "ui/accessibility.rs"]
mod accessibility;
use accessibility::{announcement, status_text};
#[path = "app/app_actions.rs"]
mod app_actions;
#[path = "app/app_lifecycle.rs"]
mod app_lifecycle;
#[path = "system/app_lock.rs"]
mod app_lock;
use app_lock::{AppLock, LockState};
#[path = "app/app_state.rs"]
mod app_state;
#[path = "views/app_view.rs"]
mod app_view;
#[path = "ui/centered_screen.rs"]
mod centered_screen;
#[path = "views/lock_view.rs"]
mod lock_view;
use centered_screen::centered_screen;
#[path = "ui/brand.rs"]
mod brand;
#[path = "ui/card_details.rs"]
mod card_details;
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
#[path = "ui/composer_strength.rs"]
mod composer_strength;
#[path = "views/composer_view.rs"]
mod composer_view;
#[path = "views/confirmation_view.rs"]
mod confirmation_view;
mod constants;
#[path = "input/editor_input.rs"]
mod editor_input;
#[path = "app/entry_access.rs"]
mod entry_access;
#[path = "views/entry_actions_view.rs"]
mod entry_actions_view;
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
#[path = "ui/icons.rs"]
mod icons;
#[path = "input/keyboard.rs"]
mod keyboard;
#[path = "ui/loading_spinner.rs"]
mod loading_spinner;
#[path = "views/move_entry_view.rs"]
mod move_entry_view;
#[path = "ui/move_folder_list.rs"]
mod move_folder_list;
#[path = "app/move_operations.rs"]
mod move_operations;
#[path = "app/onboarding_operations.rs"]
mod onboarding_operations;
#[path = "views/onboarding_view.rs"]
mod onboarding_view;
mod qr_code;
#[path = "views/qr_code_view.rs"]
mod qr_code_view;
#[path = "app/qr_operations.rs"]
mod qr_operations;
#[path = "security/recipient_suggestion.rs"]
mod recipient_suggestion;
#[path = "ui/scroll.rs"]
mod scroll;
#[path = "input/search.rs"]
mod search;
#[path = "system/store_picker.rs"]
mod store_picker;
#[path = "input/text_input_ime.rs"]
mod text_input_ime;
use keyboard::FocusTarget;
#[path = "input/text_input_state.rs"]
mod text_input_state;
#[path = "input/text_input_views.rs"]
mod text_input_views;
#[path = "ui/theme.rs"]
mod theme;
#[path = "views/titlebar_view.rs"]
mod titlebar_view;
use app_state::{
    AppState, MoveDialogState, NotificationKind, PendingConfirmation, SidebarRow,
    TransientNotification,
};
use card_detection::{
    CardConnection, CardProbeState, CardStatusState, GpgCardWatcherState, YubiKeyStatusState,
    YubiKeyUsbWatcherState,
};
use cli::Options;
use composer_mode::{ComposerMode, OverwriteConfirmation};
use fluent_bundle::FluentArgs;
use gpui::{
    App, Bounds, Context, CursorStyle, Div, FocusHandle, FontWeight, Image, ImageFormat,
    KeyBinding, ResizeEdge, ScrollStrategy, SharedString, Subscription, TitlebarOptions,
    UniformListScrollHandle, Window, WindowBounds, WindowOptions, actions, canvas, div, img,
    prelude::*, px, rgb, size, uniform_list,
};
use gpui_pass_core::{
    Cancellation, CardEvent, CardObservation, ENTRY_SUFFIX, Entry, EntryRevision, EntryTransfer,
    Error, GeneratorOptions, Gpg, MAX_MEMORABLE_WORDS, MIN_MEMORABLE_WORDS, OperationProgress,
    OperationStatus, RevealRequest, Secret, Session, Store, configured_signing_keys,
    generate_memorable_password, generate_pass_default_password, harden_process,
};
use icons::icon;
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
use theme::{ButtonStyle, Theme, Type, Typography, space};
use zeroize::{Zeroize, Zeroizing};

type OnboardingResult = Result<(), Error>;

type VersionedSecretResult = Result<(Secret, Option<EntryRevision>), Error>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Screen {
    Locked,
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
    wake: async_channel::Sender<()>,
    timer: Option<(Instant, gpui::Task<()>)>,
    _activation: Subscription,
    _input: Option<Subscription>,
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
        eprintln!("{}", i18n::label("startup-hardening-failed"));
        std::process::exit(1);
    }
    diagnostics::init();
    let application = gpui_platform::application().with_assets(icons::Icons);
    application.run(move |cx: &mut App| {
        cx.text_system()
            .add_fonts(vec![
                Cow::Borrowed(include_bytes!("../../assets/fonts/SpaceGrotesk.ttf")),
                // The variable font has no named 600 instance for GPUI to select.
                Cow::Borrowed(include_bytes!(
                    "../../assets/fonts/SpaceGrotesk-SemiBold.ttf"
                )),
                Cow::Borrowed(include_bytes!(
                    "../../assets/fonts/SofiaSansExtraCondensed.ttf"
                )),
                Cow::Borrowed(include_bytes!("../../assets/fonts/JetBrainsMono.ttf")),
            ])
            .expect("load bundled fonts");
        app_actions::bind_keys(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1120.), px(780.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(940.), px(640.))),
                is_resizable: true,
                titlebar: Some(TitlebarOptions {
                    title: Some(i18n::label("window-title")),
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
        );
        cx.spawn(async move |cx| match opening.await {
            Ok(_) => cx.update(|cx| cx.activate(true)),
            Err(_) => {
                eprintln!("{}", i18n::label("startup-window-failed"));
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
