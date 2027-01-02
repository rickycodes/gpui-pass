use super::*;

mod accessibility;
mod confirmations;
mod editing;
mod layout;
mod qr;
mod secrets;
mod shortcuts;
mod transfers;
mod writes;

// Observe the layout after GPUI has shaped and wrapped the actual text child.
#[derive(Default)]
pub(super) struct TextProbe(pub std::cell::RefCell<Option<gpui::TextLayout>>);
impl gpui::Global for TextProbe {}

fn rendered_text(visual: &mut gpui::VisualTestContext) -> gpui::TextLayout {
    visual.update(|_, cx| cx.global::<TextProbe>().0.take().expect("no text rendered"))
}

fn reveal_demo_entry(app: &mut PassApp, now: Instant) {
    let request = app.state.session.begin_reveal().unwrap();
    let secret = Secret::from_bytes(Zeroizing::new(b"demo secret".to_vec())).unwrap();
    assert!(app.state.session.finish_reveal(&request, secret, true, now));
}

fn open_demo_shortcut_view(
    cx: &mut gpui::TestAppContext,
    view: Screen,
    revealed: bool,
) -> gpui::WindowHandle<PassApp> {
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: true,
        loading_demo: false,
        onboarding_demo: false,
    };
    cx.add_window(move |window, cx| {
        let mut app = PassApp::new(options, window, cx);
        assert!(!app.state.entries.is_empty(), "demo store has entries");
        if revealed {
            reveal_demo_entry(&mut app, cx.background_executor().now());
        }
        match view {
            Screen::Entries => {}
            Screen::QrCode => {
                app.show_entry_qr(window, cx);
                app.set_message("Touch your YubiKey".to_owned());
            }
            Screen::CardStatus => app.show_card_status(window, cx),
            Screen::Composer => {
                app.state.navigation.open_composer();
                app.state.custom_entry_name_focus.focus(window, cx);
                cx.notify();
            }
            _ => {
                unreachable!("only visible shortcut views are opened here")
            }
        }
        app
    })
}

fn open_test_store(
    cx: &mut gpui::TestAppContext,
) -> (gpui::WindowHandle<PassApp>, tempfile::TempDir) {
    cx.background_executor.allow_parking();
    cx.update(app_actions::bind_keys);
    let directory = tempfile::tempdir().unwrap();
    let store_path = directory.path();
    std::fs::create_dir_all(store_path.join("work")).unwrap();
    std::fs::create_dir_all(store_path.join("personal")).unwrap();
    std::fs::write(store_path.join("work/login.gpg"), b"ciphertext").unwrap();
    std::fs::write(store_path.join("personal/other.gpg"), b"ciphertext").unwrap();
    std::fs::write(store_path.join("top-level.gpg"), b"ciphertext").unwrap();
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: false,
        loading_demo: false,
        onboarding_demo: false,
    };
    let window = cx.open_window(size(px(1120.), px(780.)), move |window, cx| {
        let mut app = PassApp::new(options, window, cx);
        let store = Store::open(store_path).unwrap();
        let source = Entry::from_relative_file("top-level.gpg").unwrap();
        app.state.entries = store.entries().unwrap();
        app.state.store = Some(store);
        app.filter(cx);
        app.state.session.select(Some(source));
        app
    });
    (window, directory)
}
