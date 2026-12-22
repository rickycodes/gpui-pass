use super::*;

#[test]
fn duplicate_is_independent_and_never_replaces_a_destination() {
    let (directory, gpg, store, source) = fake_gpg("sys.exit(2)");
    let root = directory.path();
    fs::write(root.join(".gpg-id"), b"a\nb\n").unwrap();
    fs::create_dir(root.join("target")).unwrap();
    fs::write(root.join("target/.gpg-id"), b"b\na\n").unwrap();
    let destination = Entry::from_relative_file("target/new/copy.gpg").unwrap();
    let duplicate = |entry, cancel: &Cancellation| {
        gpg.transfer_entry(
            EntryTransfer::Duplicate,
            &store,
            &source,
            entry,
            cancel,
            &OperationProgress::new(ENCRYPTING),
        )
    };
    let cancelled = Cancellation::default();
    cancelled.cancel();
    assert!(matches!(
        duplicate(&destination, &cancelled),
        Err(Error::Cancelled)
    ));
    assert!(!root.join(destination.relative_file()).exists());
    let cancel = Cancellation::default();
    assert!(matches!(
        duplicate(&source, &cancel),
        Err(Error::InvalidEntry)
    ));
    assert!(!duplicate(&destination, &cancel).unwrap());
    let path = root.join(destination.relative_file());
    assert_eq!(fs::read(&path).unwrap(), b"ciphertext");
    fs::write(&path, b"changed independently").unwrap();
    assert!(matches!(
        duplicate(&destination, &cancel),
        Err(Error::EntryAlreadyExists)
    ));
    assert_eq!(fs::read(&path).unwrap(), b"changed independently");
    assert_eq!(fs::read(root.join("entry.gpg")).unwrap(), b"ciphertext");
}

#[test]
fn duplicate_reencrypts_for_destination_and_rejects_source_changes() {
    let (directory, gpg, store, source) = fake_gpg(
        r#"import pathlib
if "--decrypt" in sys.argv:
    sys.stdout.buffer.write(b"password\nuser: alice\n")
elif "--encrypt" in sys.argv:
    assert sys.argv[sys.argv.index("--recipient") + 1] == "new"
    root = pathlib.Path(__file__).parent
    if (root / "change").exists():
        (root / "entry.gpg").write_bytes(b"external edit")
    sys.stdout.buffer.write(b"new:" + sys.stdin.buffer.read())
else:
    sys.exit(2)"#,
    );
    let root = directory.path();
    fs::write(root.join(".gpg-id"), b"old\n").unwrap();
    fs::create_dir(root.join("target")).unwrap();
    fs::write(root.join("target/.gpg-id"), b"new\n").unwrap();
    let duplicate = |path: &str| {
        gpg.transfer_entry(
            EntryTransfer::Duplicate,
            &store,
            &source,
            &Entry::from_relative_file(path).unwrap(),
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        )
    };
    assert!(duplicate("target/copy.gpg").unwrap());
    assert_eq!(
        fs::read(root.join("target/copy.gpg")).unwrap(),
        b"new:password\nuser: alice\n"
    );
    assert_eq!(fs::read(root.join("entry.gpg")).unwrap(), b"ciphertext");
    fs::write(root.join("change"), b"").unwrap();
    assert!(matches!(
        duplicate("target/other.gpg"),
        Err(Error::EntryConflict)
    ));
    assert!(!root.join("target/other.gpg").exists());
    assert_eq!(fs::read(root.join("entry.gpg")).unwrap(), b"external edit");
}
