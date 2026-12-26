use super::*;

const FIRST_FINGERPRINT: &str = "0123456789ABCDEF0123456789ABCDEF01234567";
const SECOND_FINGERPRINT: &str = "89ABCDEF0123456789ABCDEF0123456789ABCDEF";

fn key_record(kind: &str, validity: &str, fingerprint: &str) -> String {
    format!(
        "{}\n{}",
        [kind, validity, "", "", "", "", "", "", "", "", "", ""].join(":"),
        fingerprint_record(fingerprint)
    )
}

fn fingerprint_record(fingerprint: &str) -> String {
    let mut fields = [""; 10];
    fields[0] = "fpr";
    fields[9] = fingerprint;
    fields.join(":")
}

fn uid_record(validity: &str, uid: &str) -> String {
    let mut fields = [""; 10];
    fields[0] = "uid";
    fields[1] = validity;
    fields[9] = uid;
    fields.join(":")
}

#[test]
fn suggests_email_for_one_unambiguous_secret_key() {
    let output = format!(
        "{}\n{}\n",
        key_record("sec", "u", FIRST_FINGERPRINT),
        uid_record("u", "Alice Example <alice@example.com>")
    );
    let choices = parse_recipient_choices(&output);
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].email.as_deref(), Some("alice@example.com"));
    assert_eq!(choices[0].fingerprint, FIRST_FINGERPRINT);
    assert_eq!(single_email_suggestion(&choices), Some("alice@example.com"));
}

#[test]
fn returns_distinct_choices_for_multiple_keys_or_emails() {
    let multiple_keys = format!(
        "{}\n{}\n{}\n{}\n",
        key_record("sec", "u", FIRST_FINGERPRINT),
        uid_record("u", "Alice <alice@example.com>"),
        key_record("sec", "u", SECOND_FINGERPRINT),
        uid_record("u", "Bob <bob@example.com>")
    );
    let choices = parse_recipient_choices(&multiple_keys);
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0].fingerprint, FIRST_FINGERPRINT);
    assert_eq!(choices[1].fingerprint, SECOND_FINGERPRINT);
    assert_eq!(single_email_suggestion(&choices), None);

    let multiple_emails = format!(
        "{}\n{}\n{}\n",
        key_record("sec", "u", FIRST_FINGERPRINT),
        uid_record("u", "Alice <alice@example.com>"),
        uid_record("u", "Alice <other@example.com>")
    );
    assert_eq!(parse_recipient_choices(&multiple_emails).len(), 2);
    let shared_email = format!(
        "{}\n{}\n{}\n{}\n",
        key_record("sec", "u", FIRST_FINGERPRINT),
        uid_record("u", "Alice <alice@example.com>"),
        key_record("sec", "u", SECOND_FINGERPRINT),
        uid_record("u", "Alice <alice@example.com>")
    );
    let choices = parse_recipient_choices(&shared_email);
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0].email, choices[1].email);
    assert_ne!(choices[0].fingerprint, choices[1].fingerprint);
}

#[test]
fn leaves_empty_and_unusable_keyrings_without_suggestions() {
    assert!(parse_recipient_choices("").is_empty());
    let unavailable = format!(
        "{}\n{}\n",
        key_record("sec#", "u", FIRST_FINGERPRINT),
        uid_record("u", "Alice <alice@example.com>")
    );
    assert!(parse_recipient_choices(&unavailable).is_empty());
    let expired = format!(
        "{}\n{}\n",
        key_record("sec", "e", FIRST_FINGERPRINT),
        uid_record("u", "Alice <alice@example.com>")
    );
    assert!(parse_recipient_choices(&expired).is_empty());
}

#[test]
fn supports_keys_without_email_uids_and_decodes_gpg_escapes() {
    let output = format!(
        "{}\n{}\n",
        key_record("sec", "u", FIRST_FINGERPRINT),
        uid_record("u", "Alice Example")
    );
    let choices = parse_recipient_choices(&output);
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].email, None);
    assert_eq!(choices[0].label, "Alice Example");
    assert_eq!(
        email_from_uid(&decode_colon_field("Alice%20%3Calice%40example.com%3E").unwrap())
            .as_deref(),
        Some("alice@example.com")
    );
}

#[cfg(unix)]
fn fake_gpg(body: &str) -> tempfile::TempPath {
    use std::os::unix::fs::PermissionsExt;
    let executable = tempfile::NamedTempFile::new().unwrap().into_temp_path();
    std::fs::write(
        &executable,
        format!("#!/usr/bin/python3\nimport sys, time\n{body}\n"),
    )
    .unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
    executable
}

#[cfg(unix)]
#[test]
fn key_discovery_stops_hung_and_oversized_gpg_output() {
    let hung = fake_gpg("time.sleep(30)");
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        let choices = discover_recipients_with_limits(
            &hung,
            &Cancellation::default(),
            Duration::from_millis(100),
            RECIPIENT_DISCOVERY_OUTPUT_LIMIT,
        );
        send.send(choices).unwrap();
    });
    let choices = receive
        .recv_timeout(Duration::from_secs(3))
        .expect("key discovery did not stop the hung GPG process");
    worker.join().unwrap();
    assert!(choices.is_empty());

    let noisy = fake_gpg("sys.stdout.buffer.write(b'x' * 1048577)");
    assert!(
        discover_recipients_with_limits(
            &noisy,
            &Cancellation::default(),
            RECIPIENT_DISCOVERY_TIMEOUT,
            RECIPIENT_DISCOVERY_OUTPUT_LIMIT,
        )
        .is_empty()
    );
}
