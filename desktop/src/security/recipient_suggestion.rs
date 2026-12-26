use crate::{Cancellation, i18n};
use fluent_bundle::FluentArgs;
use std::{
    collections::BTreeMap,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

const RECIPIENT_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(15);
const RECIPIENT_DISCOVERY_OUTPUT_LIMIT: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecipientChoice {
    pub(crate) label: String,
    pub(crate) email: Option<String>,
    pub(crate) fingerprint: String,
}

struct SecretKey {
    valid: bool,
    fingerprint: Option<String>,
    user_ids: Vec<String>,
}

pub(crate) fn discover_recipients(
    executable: &Path,
    cancel: &Cancellation,
) -> Vec<RecipientChoice> {
    discover_recipients_with_limits(
        executable,
        cancel,
        RECIPIENT_DISCOVERY_TIMEOUT,
        RECIPIENT_DISCOVERY_OUTPUT_LIMIT,
    )
}

fn discover_recipients_with_limits(
    executable: &Path,
    cancel: &Cancellation,
    timeout: Duration,
    output_limit: usize,
) -> Vec<RecipientChoice> {
    if cancel.is_cancelled() {
        return Vec::new();
    }
    let Ok(child) = Command::new(executable)
        .args([
            "--no-options",
            "--batch",
            "--no-tty",
            "--with-colons",
            "--fingerprint",
            "--list-secret-keys",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return Vec::new();
    };
    let Ok(output) =
        crate::process_output::collect_with_limit(child, Some(timeout), output_limit, Some(cancel))
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(output) = std::str::from_utf8(&output.stdout) else {
        return Vec::new();
    };
    parse_recipient_choices(output)
}

pub(crate) fn single_email_suggestion(choices: &[RecipientChoice]) -> Option<&str> {
    let [choice] = choices else { return None };
    choice.email.as_deref()
}

fn parse_recipient_choices(output: &str) -> Vec<RecipientChoice> {
    let mut keys = Vec::new();
    let mut current: Option<SecretKey> = None;

    for line in output.lines() {
        let mut fields = line.split(':');
        let kind = fields.next();
        let status = fields.next();
        // After kind and status, skip seven fields to reach the fingerprint or UID.
        match kind {
            Some("sec" | "sec>") => {
                if let Some(key) = current.take() {
                    keys.push(key);
                }
                current = Some(SecretKey {
                    valid: valid_status(status),
                    fingerprint: None,
                    user_ids: Vec::new(),
                });
            }
            Some("fpr") => {
                if let Some(key) = current.as_mut()
                    && key.fingerprint.is_none()
                {
                    key.fingerprint = fields.nth(7).and_then(fingerprint);
                }
            }
            Some("uid") => {
                let Some(key) = current.as_mut() else {
                    continue;
                };
                if key.valid
                    && valid_status(status)
                    && let Some(mut label) = fields.nth(7).and_then(decode_colon_field)
                {
                    label.retain(|character| !character.is_control());
                    if !label.is_empty() {
                        key.user_ids.push(label);
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(key) = current {
        keys.push(key);
    }

    keys.into_iter()
        .filter(|key| key.valid)
        .flat_map(SecretKey::into_choices)
        .collect()
}

impl SecretKey {
    fn into_choices(self) -> Vec<RecipientChoice> {
        let Some(fingerprint) = self.fingerprint else {
            return Vec::new();
        };
        let mut emails = BTreeMap::new();
        for uid in &self.user_ids {
            if let Some(email) = email_from_uid(uid) {
                emails.entry(email).or_insert_with(|| uid.clone());
            }
        }

        if emails.is_empty() {
            return vec![RecipientChoice {
                label: self.user_ids.into_iter().next().unwrap_or_else(|| {
                    let mut args = FluentArgs::new();
                    args.set("fingerprint", fingerprint.as_str());
                    i18n::text_with_args("gpg-key-label", &args)
                }),
                email: None,
                fingerprint,
            }];
        }

        emails
            .into_iter()
            .map(|(email, label)| RecipientChoice {
                label,
                email: Some(email),
                fingerprint: fingerprint.clone(),
            })
            .collect()
    }
}

fn valid_status(status: Option<&str>) -> bool {
    status.is_some_and(|status| matches!(status, "-" | "q" | "n" | "m" | "f" | "u"))
}

fn fingerprint(field: &str) -> Option<String> {
    (matches!(field.len(), 40 | 64) && field.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| field.to_owned())
}

fn email_from_uid(uid: &str) -> Option<String> {
    let email = if let Some(start) = uid.rfind('<') {
        let end = uid[start + 1..].find('>')? + start + 1;
        &uid[start + 1..end]
    } else if uid.contains('@') && !uid.chars().any(char::is_whitespace) {
        uid
    } else {
        return None;
    };
    let (local, domain) = email.split_once('@')?;
    (!local.is_empty() && !domain.is_empty()).then(|| email.to_owned())
}

fn decode_colon_field(field: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(field.len());
    let mut chars = field.bytes();
    while let Some(byte) = chars.next() {
        if byte == b'%' {
            let high = hex_value(chars.next()?)?;
            let low = hex_value(chars.next()?)?;
            bytes.push((high << 4) | low);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    include!("../tests/recipient_suggestion.rs");
}
