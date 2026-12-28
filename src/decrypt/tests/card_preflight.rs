use super::*;

const CARD: &str = r#"from pathlib import Path
root = Path(__file__).parent
if '--card-status' in sys.argv:
    assert sys.argv[-1] == 'all' and '--pinentry-mode' in sys.argv
    if (root/'ready').exists(): print('Reader:fixture:AID:D27600012401:')
    else: print('AID:::')
elif '--list-only' in sys.argv:
    assert sys.stdin.buffer.read() == b'ciphertext'
    print('[GNUPG:] ENC_TO 1234567890ABCDEF 1 0')
    if (root/'mixed').exists(): print('[GNUPG:] ENC_TO ABCDEF1234567890 1 0')
elif '--list-secret-keys' in sys.argv:
    print('ssb:u:2048:1:1234567890ABCDEF:0::::::e:::D27600012401:')
    print('sec:u:2048:1:ABCDEF1234567890:0::::::e:::+:')
else:
    (root/'prompt').touch()
    assert sys.stdin.buffer.read() == b'ciphertext'
    print('fixture')"#;

#[test]
fn missing_card_stops_before_pinentry_and_retry_rescans() {
    let (dir, gpg, store, entry) = fake_gpg(CARD);
    let gpg = gpg.with_card_preflight(true);
    let cancel = Cancellation::default();
    assert!(matches!(
        gpg.decrypt(&store, &entry, &cancel),
        Err(Error::CardNotReady)
    ));
    assert!(!dir.path().join("prompt").exists());
    fs::write(dir.path().join("ready"), "").unwrap();
    assert_eq!(
        gpg.decrypt(&store, &entry, &cancel).unwrap().expose(),
        "fixture\n"
    );
}

#[test]
fn software_recipient_can_still_decrypt_after_card_miss() {
    let (dir, gpg, store, entry) = fake_gpg(CARD);
    fs::write(dir.path().join("mixed"), "").unwrap();
    let (secret, _) = gpg
        .with_card_preflight(true)
        .decrypt_with_revision(
            &store,
            &entry,
            &Cancellation::default(),
            &OperationProgress::new(UNLOCKING),
        )
        .unwrap();
    assert_eq!(secret.expose(), "fixture\n");
}

#[test]
fn cancelled_rescan_does_not_launch_decryption() {
    let (dir, gpg, store, entry) = fake_gpg(
        r#"from pathlib import Path
if '--card-status' in sys.argv:
    Path(__file__).with_name('started').touch()
    time.sleep(10)
else: Path(__file__).with_name('prompt').touch()"#,
    );
    let cancel = Cancellation::default();
    let worker_cancel = cancel.clone();
    let worker = thread::spawn(move || {
        gpg.with_card_preflight(true)
            .decrypt(&store, &entry, &worker_cancel)
    });
    let start = Instant::now();
    while !dir.path().join("started").exists() {
        assert!(start.elapsed() < Duration::from_secs(2));
        thread::sleep(Duration::from_millis(5));
    }
    cancel.cancel();
    assert!(matches!(
        within_deadline(move || worker.join().unwrap()),
        Err(Error::Cancelled)
    ));
    assert!(!dir.path().join("prompt").exists());
}

#[test]
fn failed_metadata_lookup_rewinds_input_and_preserves_pin_retries() {
    let (_dir, gpg, store, entry) = fake_gpg(
        r#"if '--card-status' in sys.argv: sys.exit(2)
if '--list-only' in sys.argv:
    sys.stdin.buffer.read()
    sys.exit(2)
assert sys.stdin.buffer.read() == b'ciphertext'
for event in ['CARDCTRL 1', 'CARDCTRL 3', 'CARDCTRL 1', 'PINENTRY_LAUNCHED 1', 'PINENTRY_LAUNCHED 2']:
    print('[GNUPG:] ' + event, file=sys.stderr)
print('fixture')"#,
    );
    let secret = gpg
        .with_card_preflight(true)
        .decrypt(&store, &entry, &Cancellation::default())
        .unwrap();
    assert_eq!(secret.expose(), "fixture\n");
}

#[test]
fn hung_reader_scan_is_bounded_and_does_not_block_software_decryption() {
    let (_dir, gpg, store, entry) = fake_gpg(
        r#"if '--card-status' in sys.argv: time.sleep(10)
if '--list-only' in sys.argv: print('[GNUPG:] ENC_TO 0000000000000000 1 0')
elif '--list-secret-keys' not in sys.argv: print('fixture')"#,
    );
    let result = within_deadline(move || {
        gpg.with_card_preflight(true)
            .decrypt(&store, &entry, &Cancellation::default())
    });
    assert_eq!(result.unwrap().expose(), "fixture\n");
}

#[test]
fn repeated_insertion_stops_running_child_and_discards_output() {
    let (_dir, gpg, store, entry) = fake_gpg(
        r#"print('untrusted', flush=True)
for _ in range(2): print('[GNUPG:] CARDCTRL 1 ignored', file=sys.stderr, flush=True)
time.sleep(10)"#,
    );
    let result = within_deadline(move || gpg.decrypt(&store, &entry, &Cancellation::default()));
    assert!(matches!(result, Err(Error::CardNotReady)));
}
