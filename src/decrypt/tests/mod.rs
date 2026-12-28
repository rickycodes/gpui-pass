use super::*;

mod card_preflight;
mod duplicate;
mod moves;
mod plaintext;
mod writes;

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
