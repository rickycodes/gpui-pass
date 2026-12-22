use super::*;

#[test]
fn move_with_matching_recipients_preserves_ciphertext_without_running_gpg() {
    let (directory, gpg, store, source) =
        fake_gpg("raise RuntimeError('GPG should not run for matching recipients')");
    fs::write(
        directory.path().join(".gpg-id"),
        b"recipient-a\nrecipient-b\n",
    )
    .unwrap();
    fs::create_dir(directory.path().join("target")).unwrap();
    fs::write(
        directory.path().join("target/.gpg-id"),
        b"recipient-b\nrecipient-a\n",
    )
    .unwrap();
    let destination = Entry::from_relative_file("target/entry.gpg").unwrap();

    assert!(
        !gpg.transfer_entry(
            EntryTransfer::Move,
            &store,
            &source,
            &destination,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        )
        .unwrap()
    );
    assert!(!directory.path().join("entry.gpg").exists());
    assert_eq!(
        fs::read(directory.path().join("target/entry.gpg")).unwrap(),
        b"ciphertext"
    );
}
#[test]
fn move_removes_empty_source_directories_but_preserves_policy_files() {
    let (directory, gpg, store, _) =
        fake_gpg("raise RuntimeError('GPG should not run for matching recipients')");
    fs::write(directory.path().join(".gpg-id"), b"recipient\n").unwrap();
    fs::create_dir(directory.path().join("test")).unwrap();
    fs::rename(
        directory.path().join("entry.gpg"),
        directory.path().join("test/entry.gpg"),
    )
    .unwrap();
    let source = Entry::from_relative_file("test/entry.gpg").unwrap();
    let destination = Entry::from_relative_file("entry.gpg").unwrap();

    assert!(
        !gpg.transfer_entry(
            EntryTransfer::Move,
            &store,
            &source,
            &destination,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        )
        .unwrap()
    );
    assert!(!directory.path().join("test").exists());
    assert_eq!(
        fs::read(directory.path().join("entry.gpg")).unwrap(),
        b"ciphertext"
    );

    fs::create_dir(directory.path().join("policy-folder")).unwrap();
    fs::write(
        directory.path().join("policy-folder/.gpg-id"),
        b"recipient\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("policy-folder/entry.gpg"),
        b"ciphertext",
    )
    .unwrap();
    let source = Entry::from_relative_file("policy-folder/entry.gpg").unwrap();
    let destination = Entry::from_relative_file("moved.gpg").unwrap();
    assert!(
        !gpg.transfer_entry(
            EntryTransfer::Move,
            &store,
            &source,
            &destination,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        )
        .unwrap()
    );
    assert!(directory.path().join("policy-folder/.gpg-id").exists());
    assert_eq!(
        fs::read(directory.path().join("moved.gpg")).unwrap(),
        b"ciphertext"
    );
}

#[test]
fn move_between_recipient_policies_reencrypts_before_removing_source() {
    let script = r#"data = sys.stdin.buffer.read()
if "--decrypt" in sys.argv:
    sys.stdout.buffer.write(b"plain secret\n")
elif "--encrypt" in sys.argv:
    sys.stdout.buffer.write(b"new-cipher:" + data)
else:
    sys.exit(2)"#;
    let (directory, gpg, store, _) = fake_gpg(script);
    fs::write(directory.path().join(".gpg-id"), b"old-recipient\n").unwrap();
    fs::create_dir(directory.path().join("source-folder")).unwrap();
    fs::rename(
        directory.path().join("entry.gpg"),
        directory.path().join("source-folder/entry.gpg"),
    )
    .unwrap();
    let source = Entry::from_relative_file("source-folder/entry.gpg").unwrap();
    fs::create_dir(directory.path().join("target")).unwrap();
    fs::write(directory.path().join("target/.gpg-id"), b"new-recipient\n").unwrap();
    let destination = Entry::from_relative_file("target/entry.gpg").unwrap();

    assert!(
        gpg.transfer_entry(
            EntryTransfer::Move,
            &store,
            &source,
            &destination,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        )
        .unwrap()
    );
    assert!(!directory.path().join("source-folder").exists());
    assert_eq!(
        fs::read(directory.path().join("target/entry.gpg")).unwrap(),
        b"new-cipher:plain secret\n"
    );
}

#[test]
fn failed_reencryption_leaves_source_and_destination_untouched() {
    let script = r#"if "--decrypt" in sys.argv:
    sys.stdout.buffer.write(b"plain secret\n")
else:
    sys.exit(2)"#;
    let (directory, gpg, store, source) = fake_gpg(script);
    fs::write(directory.path().join(".gpg-id"), b"old-recipient\n").unwrap();
    fs::create_dir(directory.path().join("target")).unwrap();
    fs::write(directory.path().join("target/.gpg-id"), b"new-recipient\n").unwrap();
    let destination = Entry::from_relative_file("target/entry.gpg").unwrap();

    assert!(matches!(
        gpg.transfer_entry(
            EntryTransfer::Move,
            &store,
            &source,
            &destination,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        ),
        Err(Error::EncryptionFailed)
    ));
    assert_eq!(
        fs::read(directory.path().join("entry.gpg")).unwrap(),
        b"ciphertext"
    );
    assert!(!directory.path().join("target/entry.gpg").exists());
}

#[test]
fn source_change_during_reencryption_keeps_both_copies_for_recovery() {
    let script = r#"import pathlib
data = sys.stdin.buffer.read()
if "--decrypt" in sys.argv:
    sys.stdout.buffer.write(b"plain secret\n")
elif "--encrypt" in sys.argv:
    pathlib.Path(__file__).with_name("entry.gpg").write_bytes(b"external change")
    sys.stdout.buffer.write(b"new-cipher:" + data)
else:
    sys.exit(2)"#;
    let (directory, gpg, store, source) = fake_gpg(script);
    fs::write(directory.path().join(".gpg-id"), b"old-recipient\n").unwrap();
    fs::create_dir(directory.path().join("target")).unwrap();
    fs::write(directory.path().join("target/.gpg-id"), b"new-recipient\n").unwrap();
    let destination = Entry::from_relative_file("target/entry.gpg").unwrap();

    assert!(matches!(
        gpg.transfer_entry(
            EntryTransfer::Move,
            &store,
            &source,
            &destination,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        ),
        Err(Error::MoveIncomplete)
    ));
    assert_eq!(
        fs::read(directory.path().join("entry.gpg")).unwrap(),
        b"external change"
    );
    assert_eq!(
        fs::read(directory.path().join("target/entry.gpg")).unwrap(),
        b"new-cipher:plain secret\n"
    );
}
#[test]
fn move_never_replaces_an_existing_destination() {
    let (directory, gpg, store, source) =
        fake_gpg("raise RuntimeError('GPG should not run for matching recipients')");
    fs::write(directory.path().join(".gpg-id"), b"recipient\n").unwrap();
    fs::create_dir(directory.path().join("target")).unwrap();
    fs::write(
        directory.path().join("target/entry.gpg"),
        b"existing ciphertext",
    )
    .unwrap();
    let destination = Entry::from_relative_file("target/entry.gpg").unwrap();

    assert!(matches!(
        gpg.transfer_entry(
            EntryTransfer::Move,
            &store,
            &source,
            &destination,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        ),
        Err(Error::EntryAlreadyExists)
    ));
    assert_eq!(
        fs::read(directory.path().join("entry.gpg")).unwrap(),
        b"ciphertext"
    );
    assert_eq!(
        fs::read(directory.path().join("target/entry.gpg")).unwrap(),
        b"existing ciphertext"
    );
}
#[test]
fn move_creates_missing_destination_directories() {
    let (directory, gpg, store, source) =
        fake_gpg("raise RuntimeError('GPG should not run for matching recipients')");
    fs::write(directory.path().join(".gpg-id"), b"recipient\n").unwrap();
    let destination = Entry::from_relative_file("new/archive/entry.gpg").unwrap();

    assert!(
        !gpg.transfer_entry(
            EntryTransfer::Move,
            &store,
            &source,
            &destination,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        )
        .unwrap()
    );
    assert!(!directory.path().join("entry.gpg").exists());
    assert_eq!(
        fs::read(directory.path().join("new/archive/entry.gpg")).unwrap(),
        b"ciphertext"
    );
}
