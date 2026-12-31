use super::*;

fn cancel_running_child(body: &str) {
    let (_dir, mut gpg, store, entry) = fake_gpg(body);
    gpg.timeout = Duration::from_secs(3);
    let cancel = Cancellation::default();
    let child_cancel = cancel.clone();
    let progress = OperationProgress::new(UNLOCKING);
    let worker_progress = progress.clone();
    let worker = thread::spawn(move || {
        gpg.decrypt_with_progress(&store, &entry, &child_cancel, &worker_progress)
    });
    progress.wait_for_status("status-check-security-key");
    cancel.cancel();
    assert!(matches!(worker.join().unwrap(), Err(Error::Cancelled)));
}

#[test]
fn versioned_reveal_rejects_a_file_changed_during_decryption() {
    let (dir, gpg, store, entry) = fake_gpg(
        "import pathlib\nsys.stdin.buffer.read()\npathlib.Path(__file__).with_name('entry.gpg').write_bytes(b'replaced')\nprint('secret')",
    );
    assert!(matches!(
        gpg.decrypt_with_revision(
            &store,
            &entry,
            &Cancellation::default(),
            &OperationProgress::new(UNLOCKING)
        ),
        Err(Error::EntryConflict)
    ));
    assert_eq!(fs::read(dir.path().join("entry.gpg")).unwrap(), b"replaced");
}

#[test]
fn reports_card_wait_before_completion_but_still_rejects_failed_plaintext() {
    let (dir, mut gpg, store, entry) = fake_gpg(
        "from pathlib import Path\nsys.stdout.write('untrusted plaintext')\nsys.stdout.flush()\nsys.stderr.write('private diagnostic to discard\\n[GNUPG:] PROGRESS card_busy w 0 0\\n')\nsys.stderr.flush()\nwhile not Path(__file__).with_name('finish').exists(): time.sleep(0.005)\nsys.exit(2)",
    );
    gpg.timeout = Duration::from_secs(3);
    let progress = OperationProgress::new(UNLOCKING);
    let worker_progress = progress.clone();
    let worker = thread::spawn(move || {
        gpg.decrypt_with_progress(&store, &entry, &Cancellation::default(), &worker_progress)
    });
    progress.wait_for_status("status-check-security-key");
    assert_eq!(progress.snapshot().detail, "status-security-key-busy");
    assert!(!worker.is_finished());
    fs::write(dir.path().join("finish"), b"").unwrap();
    assert!(matches!(
        worker.join().unwrap(),
        Err(Error::DecryptionFailed)
    ));
}

#[test]
fn missing_secret_key_status_returns_actionable_failure() {
    let (_dir, gpg, store, entry) = fake_gpg(
        "sys.stderr.buffer.write(b'[GNUPG:] NO_SECKEY DEADBEEF12345678\\n[GNUPG:] ERROR pkdecrypt_failed 67108881\\n[GNUPG:] DECRYPTION_FAILED\\n')\nsys.stderr.flush()\nsys.exit(2)",
    );
    let progress = OperationProgress::new(UNLOCKING);
    assert!(matches!(
        gpg.decrypt_with_progress(&store, &entry, &Cancellation::default(), &progress),
        Err(Error::MissingSecretKey)
    ));
    assert_eq!(progress.gpg_codes().error, Some(67108881));
    assert!(
        Error::MissingSecretKey
            .to_string()
            .contains("nearest .gpg-id")
    );
}

#[test]
fn older_gpg_without_status_gets_a_conditional_helper() {
    let (dir, mut gpg, store, entry) = fake_gpg(
        "from pathlib import Path\nwhile not Path(__file__).with_name('finish').exists(): time.sleep(0.005)\nprint('fixture password')",
    );
    gpg.timeout = Duration::from_secs(3);
    gpg.helper_delay = Duration::from_millis(30);
    let progress = OperationProgress::new(UNLOCKING);
    let worker_progress = progress.clone();
    let worker = thread::spawn(move || {
        gpg.decrypt_with_progress(&store, &entry, &Cancellation::default(), &worker_progress)
    });
    progress.wait_for_status(CHECK_KEY.title);
    assert_eq!(progress.snapshot(), CHECK_KEY);
    fs::write(dir.path().join("finish"), b"").unwrap();
    assert_eq!(
        worker.join().unwrap().unwrap().expose(),
        "fixture password\n"
    );
}

#[test]
fn drains_diagnostic_floods_without_deadlocking_the_child() {
    let (_dir, mut gpg, store, entry) = fake_gpg(
        "sys.stderr.buffer.write(b'x' * 131072 + b'\\n')\nsys.stderr.flush()\nprint('fixture password')",
    );
    gpg.timeout = Duration::from_secs(3);
    let progress = OperationProgress::new(UNLOCKING);
    assert_eq!(
        gpg.decrypt_with_progress(&store, &entry, &Cancellation::default(), &progress)
            .unwrap()
            .expose(),
        "fixture password\n"
    );
    assert_eq!(progress.snapshot(), UNLOCKING);
}

#[test]
fn diagnostic_floods_do_not_starve_cancellation() {
    cancel_running_child(
        "sys.stderr.buffer.write(b'x' * 131072 + b'\\n[GNUPG:] PROGRESS card_busy w 0 0\\n')\nwhile True:\n sys.stderr.buffer.write(b'x' * 65536)\n sys.stderr.flush()",
    );
}

#[test]
fn accepts_complete_multiline_output_only_after_success() {
    let (_dir, gpg, store, entry) =
        fake_gpg("sys.stdout.write('password\\nusername: test\\n\\nnotes\\n')");
    let secret = gpg
        .decrypt(&store, &entry, &Cancellation::default())
        .unwrap();
    assert_eq!(secret.expose(), "password\nusername: test\n\nnotes\n");
}

#[test]
fn never_exposes_plaintext_or_stderr_from_a_failed_decryption() {
    let (_dir, gpg, store, entry) = fake_gpg(
        "print('untrusted plaintext')\nprint('sensitive diagnostics', file=sys.stderr)\nsys.exit(2)",
    );
    assert!(matches!(
        gpg.decrypt(&store, &entry, &Cancellation::default()),
        Err(Error::DecryptionFailed)
    ));
}

#[test]
fn bounded_output_rejects_oversized_and_binary_content() {
    let (_dir, gpg, store, entry) = fake_gpg("sys.stdout.buffer.write(b'x' * 1048577)");
    assert!(matches!(
        gpg.decrypt(&store, &entry, &Cancellation::default()),
        Err(Error::SecretTooLarge)
    ));
    let (_dir, gpg, store, entry) = fake_gpg("sys.stdout.buffer.write(b'\\xff')");
    assert!(matches!(
        gpg.decrypt(&store, &entry, &Cancellation::default()),
        Err(Error::InvalidText)
    ));
}

#[test]
fn cancellation_and_deadline_stop_running_children() {
    let (_dir, mut gpg, store, entry) = fake_gpg("import signal\nsignal.alarm(10)\nsignal.pause()");
    gpg.timeout = Duration::from_millis(60);
    assert!(matches!(
        within_deadline(move || gpg.decrypt(&store, &entry, &Cancellation::default())),
        Err(Error::TimedOut)
    ));
    cancel_running_child(
        "import signal\nsignal.alarm(10)\nprint('[GNUPG:] PROGRESS card_busy w 0 0', file=sys.stderr, flush=True)\nsignal.pause()",
    );
}

#[test]
fn refuses_symlink_swaps_hardlinks_and_parent_directory_swaps() {
    let (dir, gpg, store, entry) = fake_gpg("print('must never be reached')");
    let outside = tempdir().unwrap();
    let outside_file = outside.path().join("outside.gpg");
    fs::write(&outside_file, b"outside ciphertext").unwrap();
    fs::remove_file(dir.path().join("entry.gpg")).unwrap();
    symlink(&outside_file, dir.path().join("entry.gpg")).unwrap();
    assert!(matches!(
        gpg.decrypt(&store, &entry, &Cancellation::default()),
        Err(Error::InvalidEntry)
    ));
    fs::remove_file(dir.path().join("entry.gpg")).unwrap();
    fs::hard_link(&outside_file, dir.path().join("entry.gpg")).unwrap();
    assert!(matches!(
        gpg.decrypt(&store, &entry, &Cancellation::default()),
        Err(Error::InvalidEntry)
    ));
    symlink(outside.path(), dir.path().join("nested")).unwrap();
    let entry = Entry::from_relative_file("nested/outside.gpg").unwrap();
    assert!(matches!(
        gpg.decrypt(&store, &entry, &Cancellation::default()),
        Err(Error::InvalidEntry)
    ));
}

#[test]
fn metacharacter_names_are_read_from_stdin_not_command_arguments() {
    let (dir, gpg, store, _) = fake_gpg(
        "assert sys.stdin.buffer.read() == b'ciphertext'\nassert not any('touch' in arg for arg in sys.argv)\nprint('safe')",
    );
    let entry = Entry::from_relative_file("--output $(touch marker); 'quoted'.gpg").unwrap();
    fs::write(dir.path().join(entry.relative_file()), b"ciphertext").unwrap();
    assert_eq!(
        gpg.decrypt(&store, &entry, &Cancellation::default())
            .unwrap()
            .expose(),
        "safe\n"
    );
    assert!(!dir.path().join("marker").exists());
}

#[test]
fn pinned_root_survives_store_path_replacement() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("store");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("original.gpg"), b"original").unwrap();
    fs::write(root.join(".gpg-id"), b"original-recipient\n").unwrap();
    let store = Store::open(&root).unwrap();
    fs::rename(&root, directory.path().join("moved")).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(root.join("replacement.gpg"), b"replacement").unwrap();
    assert_eq!(store.entries().unwrap()[0].name(), "original");
    assert!(store.has_root_recipient_policy().unwrap());
    assert!(
        !Store::open(&root)
            .unwrap()
            .has_root_recipient_policy()
            .unwrap()
    );
    assert!(
        store
            .open_entry(&Entry::from_relative_file("replacement.gpg").unwrap())
            .is_err()
    );
}
