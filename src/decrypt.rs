use crate::{
    Entry, EntryRevision, Error, GeneratorOptions, OperationProgress, Secret, Store,
    generate_memorable_password,
    gpg_status::{CHECK_KEY, ENCRYPTING, GpgFailure, StatusReader, UNLOCKING},
    secret::MAX_SECRET_BYTES,
    store::{MAX_RECIPIENTS_BYTES, RecipientPolicy},
};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const MAX_CIPHERTEXT_BYTES: usize = 2 * MAX_SECRET_BYTES;
const SIGNATURE_VERIFY_TIMEOUT: Duration = Duration::from_secs(15);

const GPG_BASE_ARGS: &[&str] = &[
    "--no-options",
    "--batch",
    "--no-tty",
    "--no-auto-key-retrieve",
    "--no-auto-key-import",
];

#[cfg(unix)]
const GPG_STREAM_ARGS: &[&str] = &["--output", "-", "--status-fd", "2"];

struct TemporaryFiles(Vec<PathBuf>);

impl Drop for TemporaryFiles {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryTransfer {
    Move,
    Duplicate,
}

#[derive(Clone)]
pub struct Gpg {
    executable: PathBuf,
    timeout: Duration,
    helper_delay: Duration,
}

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[path = "decrypt_encrypt.rs"]
mod decrypt_encrypt;
#[path = "decrypt_operations.rs"]
mod decrypt_operations;
#[path = "decrypt_plaintext.rs"]
mod decrypt_plaintext;
#[path = "decrypt_unlock.rs"]
mod decrypt_unlock;
pub use decrypt_unlock::UnlockPolicy;
#[path = "decrypt_validation.rs"]
mod decrypt_validation;
impl Gpg {
    pub fn new(executable: impl AsRef<Path>) -> Result<Self, Error> {
        let executable = executable.as_ref();
        if !executable.is_absolute() || !executable.is_file() {
            return Err(Error::InvalidExecutable);
        }
        Ok(Self {
            executable: executable.to_owned(),
            timeout: Duration::from_secs(120),
            helper_delay: Duration::from_secs(2),
        })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };
    use tempfile::{TempDir, tempdir};

    fn fake_gpg(body: &str) -> (TempDir, Gpg, Store, Entry) {
        let directory = tempdir().unwrap();
        let script = directory.path().join("gpg");
        fs::write(
            &script,
            format!("#!/usr/bin/python3\nimport sys, time\n{body}\n"),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(directory.path().join("entry.gpg"), b"ciphertext").unwrap();
        let gpg = Gpg::new(script).unwrap();
        let store = Store::open(directory.path()).unwrap();
        (
            directory,
            gpg,
            store,
            Entry::from_relative_file("entry.gpg").unwrap(),
        )
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unlock_rejects_wrong_plaintext_and_cancelled_requests() {
        let (dir, gpg, store, _) = fake_gpg(
            r#"if "--encrypt" in sys.argv:
    assert "original" in sys.argv
    sys.stdin.buffer.read()
    sys.stdout.buffer.write(b"cipher")
else:
    sys.stdout.buffer.write(b"wrong answer")"#,
        );
        fs::write(dir.path().join(".gpg-id"), "original\n").unwrap();
        let policy = store.unlock_policy().unwrap();
        fs::write(dir.path().join(".gpg-id"), "replacement\n").unwrap();
        let cancel = Cancellation::default();
        assert!(matches!(
            gpg.verify_access(&policy, &cancel),
            Err(Error::DecryptionFailed)
        ));
        cancel.cancel();
        assert!(matches!(
            gpg.verify_access(&policy, &cancel),
            Err(Error::Cancelled)
        ));
    }

    // Bound the entire call independently of the GPG worker's own deadline.
    fn within_deadline<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        thread::spawn(move || {
            let _ = send.send(work());
        });
        receive
            .recv_timeout(Duration::from_secs(2))
            .expect("GPG worker did not stop")
    }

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
            "sys.stderr.buffer.write(b'[GNUPG:] NO_SECKEY DEADBEEF12345678\\n[GNUPG:] DECRYPTION_FAILED\\n')\nsys.stderr.flush()\nsys.exit(2)",
        );
        assert!(matches!(
            gpg.decrypt(&store, &entry, &Cancellation::default()),
            Err(Error::MissingSecretKey)
        ));
        assert!(
            Error::MissingSecretKey
                .to_string()
                .contains("nearest .gpg-id")
        );
    }

    #[test]
    fn unusable_recipient_status_returns_actionable_failure() {
        let (_dir, gpg, _, _) = fake_gpg(
            "sys.stderr.buffer.write(b'[GNUPG:] INV_RECP 1 missing@example.test\\n[GNUPG:] NO_RECP 0\\n')\nsys.stderr.flush()\nsys.exit(2)",
        );
        let secret = Secret::from_bytes(Zeroizing::new(b"secret".to_vec())).unwrap();
        assert!(matches!(
            gpg.encrypt_secret(
                &secret,
                &["missing@example.test".into()],
                &Cancellation::default(),
                &OperationProgress::new(ENCRYPTING),
                false,
            ),
            Err(Error::RecipientUnavailable)
        ));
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
        let (_dir, mut gpg, store, entry) =
            fake_gpg("import signal\nsignal.alarm(10)\nsignal.pause()");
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
    assert sys.argv[sys.argv.index("--recipient")+1] == "new"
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
}
