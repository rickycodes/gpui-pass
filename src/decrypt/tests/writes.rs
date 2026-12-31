use super::*;

#[test]
fn checked_updates_preserve_external_changes_before_or_during_encryption() {
    let (dir, gpg, store, entry) =
        fake_gpg("sys.stdout.buffer.write(b'cipher:' + sys.stdin.buffer.read())");
    fs::write(dir.path().join(".gpg-id"), b"fixture-recipient\n").unwrap();
    let revision = store.entry_revision(&entry).unwrap();
    fs::write(dir.path().join("entry.gpg"), b"external edit").unwrap();
    let secret = Secret::from_bytes(Zeroizing::new(b"local edit".to_vec())).unwrap();
    let progress = OperationProgress::new(ENCRYPTING);
    assert!(matches!(
        gpg.update_entry_if_unchanged(
            &store,
            &entry,
            &secret,
            &revision,
            &Cancellation::default(),
            &progress
        ),
        Err(Error::EntryConflict)
    ));
    assert_eq!(
        fs::read(dir.path().join("entry.gpg")).unwrap(),
        b"external edit"
    );

    let revision = store.entry_revision(&entry).unwrap();
    fs::write(dir.path().join("gpg"), "#!/usr/bin/python3\nimport sys, pathlib\nsys.stdin.buffer.read()\npathlib.Path(__file__).with_name('entry.gpg').write_bytes(b'changed during encryption')\nsys.stdout.buffer.write(b'new ciphertext')\n").unwrap();
    assert!(matches!(
        gpg.update_entry_if_unchanged(
            &store,
            &entry,
            &secret,
            &revision,
            &Cancellation::default(),
            &progress
        ),
        Err(Error::EntryConflict)
    ));
    assert_eq!(
        fs::read(dir.path().join("entry.gpg")).unwrap(),
        b"changed during encryption"
    );
}

#[test]
fn checked_save_returns_the_revision_for_a_followup_edit() {
    let (dir, gpg, store, entry) =
        fake_gpg("sys.stdout.buffer.write(b'cipher:' + sys.stdin.buffer.read())");
    fs::write(dir.path().join(".gpg-id"), b"fixture-recipient\n").unwrap();
    let secret = Secret::from_bytes(Zeroizing::new(b"updated".to_vec())).unwrap();
    let update = |revision: &EntryRevision| {
        gpg.update_entry_if_unchanged(
            &store,
            &entry,
            &secret,
            revision,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
        )
    };
    let first = update(&store.entry_revision(&entry).unwrap()).unwrap();
    let second = update(&first).unwrap();
    assert_eq!(second, store.entry_revision(&entry).unwrap());
    fs::write(dir.path().join("entry.gpg"), b"another writer").unwrap();
    assert!(matches!(update(&second), Err(Error::EntryConflict)));
}

#[test]
fn edits_preserve_exact_multiline_bytes_and_generated_entries_add_one_newline() {
    let (dir, gpg, store, entry) =
        fake_gpg("sys.stdout.buffer.write(b'cipher:' + sys.stdin.buffer.read())");
    fs::write(dir.path().join(".gpg-id"), b"fixture-recipient\n").unwrap();
    let progress = OperationProgress::new(ENCRYPTING);
    for text in ["password\nnotes\n", "password\nnotes", ""] {
        let secret = Secret::from_bytes(Zeroizing::new(text.as_bytes().to_vec())).unwrap();
        for _ in 0..2 {
            gpg.update_entry(&store, &entry, &secret, &Cancellation::default(), &progress)
                .unwrap();
            assert_eq!(
                &fs::read(dir.path().join("entry.gpg")).unwrap()[7..],
                text.as_bytes()
            );
        }
    }
    let secret = Secret::from_bytes(Zeroizing::new(b"generated".to_vec())).unwrap();
    let new_entry = Entry::from_relative_file("new.gpg").unwrap();
    gpg.encrypt_new_entry(
        &store,
        &new_entry,
        &secret,
        &Cancellation::default(),
        &progress,
    )
    .unwrap();
    assert_eq!(
        fs::read(dir.path().join("new.gpg")).unwrap(),
        b"cipher:generated\n"
    );
}

#[test]
fn encryption_drains_output_before_child_reads_large_input() {
    let (_dir, mut gpg, _, _) = fake_gpg(
        "sys.stderr.buffer.write(b'x' * 131072 + b'\\n')\nsys.stderr.flush()\nsys.stdout.buffer.write(sys.stdin.buffer.read())",
    );
    gpg.timeout = Duration::from_secs(5);
    let secret = Secret::from_bytes(Zeroizing::new(vec![b'x'; MAX_SECRET_BYTES])).unwrap();
    let output = gpg
        .encrypt_secret(
            &secret,
            &["fixture".into()],
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
            false,
        )
        .unwrap();
    assert_eq!(output.len(), MAX_SECRET_BYTES);
}

#[test]
fn encryption_deadline_applies_when_child_never_reads_stdin() {
    let (_dir, mut gpg, _, _) = fake_gpg("import signal\nsignal.alarm(10)\nsignal.pause()");
    gpg.timeout = Duration::from_millis(80);
    let secret = Secret::from_bytes(Zeroizing::new(vec![b'x'; MAX_SECRET_BYTES])).unwrap();
    assert!(matches!(
        within_deadline(move || gpg.encrypt_secret(
            &secret,
            &["fixture".into()],
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING),
            false
        )),
        Err(Error::TimedOut)
    ));
}

#[test]
fn detached_recipient_signatures_require_configured_trust_key() {
    let (dir, gpg, store, entry) = fake_gpg("raise AssertionError('must not encrypt')");
    fs::write(dir.path().join(".gpg-id"), b"fixture\n").unwrap();
    fs::write(dir.path().join(".gpg-id.sig"), b"signature").unwrap();
    let secret = Secret::from_bytes(Zeroizing::new(b"edited".to_vec())).unwrap();
    assert!(matches!(
        gpg.update_entry(
            &store,
            &entry,
            &secret,
            &Cancellation::default(),
            &OperationProgress::new(ENCRYPTING)
        ),
        Err(Error::RecipientSignatureRequired)
    ));
    assert_eq!(
        fs::read(dir.path().join("entry.gpg")).unwrap(),
        b"ciphertext"
    );
}

#[test]
fn unusable_recipient_status_returns_actionable_failure() {
    let (_dir, gpg, _, _) = fake_gpg(
        "sys.stderr.buffer.write(b'[GNUPG:] INV_RECP 1 missing@example.test\\n[GNUPG:] NO_RECP 0\\n[GNUPG:] FAILURE encrypt 53\\n')\nsys.stderr.flush()\nsys.exit(2)",
    );
    let secret = Secret::from_bytes(Zeroizing::new(b"secret".to_vec())).unwrap();
    let progress = OperationProgress::new(ENCRYPTING);
    assert!(matches!(
        gpg.encrypt_secret(
            &secret,
            &["missing@example.test".into()],
            &Cancellation::default(),
            &progress,
            false,
        ),
        Err(Error::RecipientUnavailable)
    ));
    assert_eq!(progress.gpg_codes().recipient_reason, Some(1));
    assert_eq!(progress.gpg_codes().failure, Some(53));
}
