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

            app.cancel_move_entry(cx);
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
            assert!(app.state.custom_entry_name.is_empty());
            app.poll_card_connection(cx);
            assert!(app.state.card_probe_state.gpg.check.is_some());
            assert!(!app.state.card_probe_state.gpg.refresh_pending);
        })
        .unwrap();
}
