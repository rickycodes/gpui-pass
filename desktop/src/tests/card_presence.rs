#[gpui::test]
fn disconnected_watchers_schedule_recovery_without_reporting_card_removal(
    cx: &mut gpui::TestAppContext,
) {
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: true,
        loading_demo: false,
        onboarding_demo: false,
    };
    let window = cx.add_window(|window, cx| PassApp::new(options, window, cx));
    window
        .update(cx, |app, _, cx| {
            let mut child = Command::new("true").spawn().unwrap();
            child.wait().unwrap();
            let child = Arc::new(Mutex::new(child));
            let (usb, events) = mpsc::channel();
            app.state.yubikey_usb_watcher.present = Some(true);
            app.state.yubikey_usb_watcher.last_scan = Some(cx.background_executor().now());
            app.state.yubikey_usb_watcher.watcher = Some(UsbCardWatcher {
                child: child.clone(),
                events,
            });
            let (gpg, events) = mpsc::channel();
            app.state.gpg_card_watcher.watcher = Some(CardWatcher { child, events });
            gpg.send(CardWatchEvent::Ready).unwrap();
            app.poll_usb_presence(cx);
            app.poll_gpg_watcher(cx);
            assert!(app.state.yubikey_usb_watcher.watcher.is_some());
            assert_eq!(app.state.gpg_card_watcher.supported, Some(true));
            drop((usb, gpg));
            app.poll_usb_presence(cx);
            app.poll_gpg_watcher(cx);
            assert_eq!(app.state.yubikey_usb_watcher.present, Some(true));
            assert!(app.state.yubikey_usb_watcher.watcher.is_none());
            assert!(app.state.yubikey_usb_watcher.retry_at.is_some());
            assert_eq!(app.state.gpg_card_watcher.supported, Some(false));
            assert!(app.state.gpg_card_watcher.watcher.is_none());
            assert!(app.state.gpg_card_watcher.retry_at.is_some());
        })
        .unwrap();
}

#[gpui::test]
fn move_defers_card_probes_but_not_usb_removal(cx: &mut gpui::TestAppContext) {
    let options = Options {
        store: None,
        gpg: PathBuf::from("/nonexistent/gpg"),
        demo: true,
        loading_demo: false,
        onboarding_demo: false,
    };
    let window = cx.add_window(|window, cx| PassApp::new(options, window, cx));
    window
        .update(cx, |app, _, cx| {
            let source = app.state.entries[0].clone();
            let mut dialog =
                MoveDialogState::new(EntryTransfer::Move, source, vec!["other".into()]);
            let (sender, receiver) = mpsc::sync_channel(1);
            dialog.pending = Some(PendingMove {
                destination: Entry::from_relative_file("target.gpg").unwrap(),
                worker: Worker {
                    cancellation: Cancellation::default(),
                    progress: OperationProgress::new(OperationStatus::working(
                        "status-preparing-entry-move",
                        "status-original-stays-until-destination-ready",
                    )),
                    receiver,
                },
            });
            app.state.move_dialog = Some(dialog);
            app.state.custom_entry_name = "target".into();
            app.state.yubikey_usb_watcher.present = Some(true);
            app.state.card_status.connection = CardConnection::Connected;
            app.state.yubikey_status.usb_reader = Some(UsbReaderDetails {
                product: String::new(),
                vendor_id: 0x1050,
                product_id: 0,
                location: String::new(),
            });
            app.start_card_check();
            app.start_yubikey_info_probe();
            app.verify_device(cx);
            assert_eq!(
                app.state.device_verification.state(),
                VerificationState::Busy
            );
            assert!(!app.state.card_probe_state.running());
            assert!(app.state.card_probe_state.gpg.refresh_pending);

            app.hide(cx);
            assert!(
                app.state
                    .pending_move()
                    .unwrap()
                    .worker
                    .cancellation
                    .is_cancelled()
            );
            app.select_move_folder("other".into(), cx);
            app.replace_custom_entry_name(Some(0..6), "changed", cx);
            assert_eq!(app.state.custom_entry_name, "target");
            app.apply_yubikey_usb_devices(HashSet::new(), cx);
            assert_eq!(
                app.state.card_status.connection,
                CardConnection::NotDetected
            );
            assert!(app.state.yubikey_status.usb_reader.is_none());
            app.state.yubikey_usb_watcher.last_scan = Some(Instant::now());
            app.poll_card_connection(cx);
            assert!(!app.state.card_probe_state.running());

            sender.send(Err(Error::Cancelled)).unwrap();
            app.poll_move_entry(cx);
            assert!(app.state.move_dialog.is_none());
            assert!(app.state.notification.as_ref().unwrap().kind == NotificationKind::Info);
            assert!(app.state.custom_entry_name.is_empty());
            app.poll_card_connection(cx);
            assert!(app.state.card_probe_state.gpg.check.is_some());
            assert!(!app.state.card_probe_state.gpg.refresh_pending);
        })
        .unwrap();
}
