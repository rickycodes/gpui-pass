use gpui_pass_core::{Entry, Error, OperationStatus, Secret, Session, Store};
use std::{fs, time::Duration};
use tempfile::tempdir;
use zeroize::Zeroizing;

fn entry(name: &str) -> Entry {
    Entry::from_relative_file(name).unwrap()
}
fn secret() -> Secret {
    Secret::from_bytes(Zeroizing::new(
        b"test-only-secret\nnotes: preserved\n".to_vec(),
    ))
    .unwrap()
}

#[test]
fn rejects_traversal_absolute_controls_and_ambiguous_paths() {
    for path in [
        "",
        "../x.gpg",
        "/x.gpg",
        "a/../x.gpg",
        "a/./x.gpg",
        "./x.gpg",
        "a//x.gpg",
        "a\\x.gpg",
        "x",
        "x.GPG",
        "x\nx.gpg",
        "x\u{202e}.gpg",
        ".gpg",
    ] {
        assert!(
            Entry::from_relative_file(path).is_err(),
            "accepted {path:?}"
        );
    }
}

#[test]
fn preserves_nested_names_and_matches_unicode_and_multiple_terms() {
    let item = entry("work/Émail/account.gpg.gpg");
    assert_eq!(item.name(), "work/Émail/account.gpg");
    assert_eq!(item.title(), "account.gpg");
    assert_eq!(item.folder(), "work/Émail");
    assert!(item.matches("éMAIL work"));
    assert!(item.matches("WORK/émail/acc"));
    assert!(!item.matches("work/account"));
    assert!(!item.matches("work personal"));
}

#[test]
fn path_matches_cover_whole_original_characters_and_merge_overlaps() {
    let item = entry("KK/İstanbul/Banana.gpg");
    let hits = |query| {
        item.match_ranges(&Entry::search_terms(query))
            .into_iter()
            .map(|range| &item.name()[range])
            .collect::<Vec<_>>()
    };
    assert_eq!(hits("ANA ana kk/i"), ["KK/İ", "anana"]);
    assert_eq!(hits("stan \u{307}"), ["İstan"]);
    assert_eq!(hits("tan an"), ["tan", "anan"]);
    assert_eq!(hits("kk/İstanbul/ba"), ["KK/İstanbul/Ba"]);
    assert!(hits("   ").is_empty());
}

#[test]
fn lists_only_ciphertext_and_preserves_store_bytes() {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("work")).unwrap();
    fs::create_dir_all(dir.path().join(".git")).unwrap();
    fs::create_dir_all(dir.path().join(".extensions")).unwrap();
    for name in [
        "work/Émail.gpg",
        "work/émail.gpg",
        "Alpha.gpg",
        "alpha.gpg",
        "alpha!.gpg",
        ".git/hidden.gpg",
        ".extensions/hidden.gpg",
        ".gpg-id",
        "notes.txt",
    ] {
        fs::write(dir.path().join(name), b"ciphertext-fixture").unwrap();
    }
    let store = Store::open(dir.path()).unwrap();
    let entries = store.entries().unwrap();
    assert_eq!(
        entries.iter().map(Entry::name).collect::<Vec<_>>(),
        ["Alpha", "alpha", "alpha!", "work/Émail", "work/émail"]
    );
    assert_eq!(
        fs::read(dir.path().join("alpha.gpg")).unwrap(),
        b"ciphertext-fixture"
    );
}

#[cfg(unix)]
#[test]
fn missing_entry_revision_is_not_misclassified_as_invalid() {
    let dir = tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(matches!(
        store.entry_revision(&entry("new-entry.gpg")),
        Err(Error::EntryNotFound)
    ));
}

#[cfg(unix)]
#[test]
fn initializes_a_pass_store_without_overwriting_existing_data() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("new-store");
    let store = Store::initialize(
        &root,
        &[
            "alice@example.com".to_owned(),
            "backup@example.com".to_owned(),
        ],
        |contents| {
            assert_eq!(contents, b"alice@example.com\nbackup@example.com\n");
            Ok(Some(b"signature".to_vec()))
        },
    )
    .unwrap();
    assert!(store.has_root_recipient_policy().unwrap());
    assert_eq!(
        fs::read(root.join(".gpg-id")).unwrap(),
        b"alice@example.com\nbackup@example.com\n"
    );
    assert_eq!(fs::read(root.join(".gpg-id.sig")).unwrap(), b"signature");
    assert!(matches!(
        Store::initialize(&root, &["other@example.com".to_owned()], |_| Ok(None)),
        Err(Error::StoreNotEmpty)
    ));

    let existing = dir.path().join("empty-store");
    fs::create_dir(&existing).unwrap();
    Store::initialize(&existing, &["alice@example.com".to_owned()], |_| Ok(None)).unwrap();
    assert_eq!(
        fs::read(existing.join(".gpg-id")).unwrap(),
        b"alice@example.com\n"
    );
}

#[cfg(unix)]
#[test]
fn initialization_rejects_unreadable_policy_before_signing_or_creating() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("new-store");
    for recipients in [
        vec!["alice bob".to_owned()],
        vec!["alice#comment".to_owned()],
        (0..257).map(|i| format!("key-{i}")).collect(),
        (0..256).map(|i| format!("{i:0256}")).collect(),
    ] {
        assert!(matches!(
            Store::initialize(&root, &recipients, |_| panic!(
                "invalid policy sent for signing"
            )),
            Err(Error::InvalidRecipients),
        ));
        assert!(!root.exists());
    }
}

#[cfg(unix)]
#[test]
fn listing_does_not_follow_symlinks() {
    use std::os::unix::fs::symlink;
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    fs::write(outside.path().join("outside.gpg"), b"ciphertext").unwrap();
    symlink(outside.path(), dir.path().join("escape")).unwrap();
    symlink(
        outside.path().join("outside.gpg"),
        dir.path().join("escape.gpg"),
    )
    .unwrap();
    assert!(
        Store::open(dir.path())
            .unwrap()
            .entries()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn selection_and_escape_cancel_pending_requests_and_reject_late_results() {
    let mut session = Session::default();
    session.select(Some(entry("first.gpg")));
    let first = session.begin_reveal().unwrap();
    session.select(Some(entry("second.gpg")));
    assert!(first.cancellation.is_cancelled());
    assert!(!session.finish_reveal(&first, secret(), true, Duration::ZERO));
    let second = session.begin_reveal().unwrap();
    session.hide();
    assert!(!session.finish_reveal(&second, secret(), true, Duration::ZERO));
    assert!(session.revealed(Duration::ZERO).is_none());
}

#[test]
fn reveal_expires_and_does_not_extend_when_read() {
    let mut session = Session::default();
    session.select(Some(entry("first.gpg")));
    let request = session.begin_reveal().unwrap();
    assert!(session.finish_reveal(&request, secret(), true, Duration::ZERO));
    assert!(session.revealed(Duration::from_secs(29)).is_some());
    assert!(session.revealed(Duration::from_secs(30)).is_none());
    assert!(session.expire(Duration::from_secs(30)));
    assert!(!session.expire(Duration::from_secs(31)));
}

#[test]
fn editing_extends_only_live_reveals_and_conflicts_keep_the_deadline() {
    let mut session = Session::default();
    session.select(Some(entry("first.gpg")));
    let request = session.begin_reveal().unwrap();
    assert!(session.finish_reveal(&request, secret(), true, Duration::ZERO));
    assert!(session.record_edit(Duration::from_secs(25)));
    assert!(session.revealed(Duration::from_secs(31)).is_some());
    session.invalidate_original();
    assert!(session.revealed(Duration::from_secs(31)).is_none());
    assert!(!session.expire(Duration::from_secs(54)));
    assert!(!session.record_edit(Duration::from_secs(55)));
    assert!(session.expire(Duration::from_secs(55)));
    assert!(!session.record_edit(Duration::from_secs(56)));
}

#[test]
fn deactivation_hides_visible_but_allows_pinentry_and_rejects_background_completion() {
    let mut session = Session::default();
    session.select(Some(entry("first.gpg")));
    let request = session.begin_reveal().unwrap();
    session.deactivate();
    assert!(!request.cancellation.is_cancelled());
    assert!(!session.finish_reveal(&request, secret(), false, Duration::ZERO));
    assert!(!session.is_pending());
    let request = session.begin_reveal().unwrap();
    assert!(session.finish_reveal(&request, secret(), true, Duration::ZERO));
    session.deactivate();
    assert!(session.revealed(Duration::ZERO).is_none());
}

#[test]
fn secrets_are_redacted_and_invalid_utf8_is_rejected() {
    assert_eq!(format!("{:?}", secret()), "Secret([REDACTED])");
    assert!(matches!(
        Secret::from_bytes(Zeroizing::new(vec![0xff])),
        Err(Error::InvalidText)
    ));
}

#[test]
fn operation_status_is_scoped_to_the_pending_request_and_clears_on_completion() {
    let mut session = Session::default();
    session.select(Some(entry("first.gpg")));
    let old = session.begin_reveal().unwrap();
    let attention = OperationStatus::attention("Check key", "Touch it if blinking.");
    old.progress.update(attention);
    assert_eq!(session.pending_status(), Some(attention));

    session.select(Some(entry("second.gpg")));
    assert!(session.pending_status().is_none());
    let current = session.begin_reveal().unwrap();
    let initial = session.pending_status();
    old.progress.update(OperationStatus::attention(
        "Old worker",
        "Must not replace current status.",
    ));
    assert_eq!(session.pending_status(), initial);

    assert!(session.finish_reveal(&current, secret(), true, Duration::ZERO));
    assert!(session.pending_status().is_none());
    let failed = session.begin_reveal().unwrap();
    assert!(session.fail_reveal(&failed));
    assert!(session.pending_status().is_none());
    session.begin_reveal().unwrap();
    session.hide();
    assert!(session.pending_status().is_none());
}
