//! Allowlisted GnuPG status decoding. Raw diagnostic text never leaves this module.
use crate::{CardEvent, Error, OperationProgress, OperationStatus};
use std::io::{self, Read};
use zeroize::Zeroizing;

pub(crate) const UNLOCKING: OperationStatus = OperationStatus::working(
    "status-unlocking-entry",
    "status-entry-hidden-during-unlock",
);
pub(crate) const CHECK_KEY: OperationStatus = OperationStatus::attention(
    "status-continue-security-key",
    "status-finish-system-prompt-and-touch",
);
pub(crate) const PINENTRY: OperationStatus = OperationStatus::attention(
    "status-complete-system-prompt",
    "status-follow-prompt-to-unlock",
);
const CARD_BUSY: OperationStatus =
    OperationStatus::attention("status-check-security-key", "status-security-key-busy");
const INSERT_CARD: OperationStatus = OperationStatus::attention(
    "status-connect-security-key",
    "status-insert-smartcard-follow-prompt",
);
const AGENT_BUSY: OperationStatus = OperationStatus::working(
    "status-waiting-for-operation",
    "status-another-app-using-security-key",
);
const DECRYPTING: OperationStatus = OperationStatus::working(
    "status-decrypting-entry",
    "status-entry-hidden-until-integrity-checks",
);
pub(crate) const ENCRYPTING: OperationStatus = OperationStatus::working(
    "status-encrypting-new-entry",
    "status-write-only-after-gnupg-success",
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GpgFailure {
    MissingSecretKey,
    RecipientUnavailable,
}

impl GpgFailure {
    pub(crate) fn into_error(self) -> Error {
        match self {
            Self::MissingSecretKey => Error::MissingSecretKey,
            Self::RecipientUnavailable => Error::RecipientUnavailable,
        }
    }
}

/// Fixed storage, bounded lines, and bounded reads per poll preserve cancellation responsiveness.
pub(crate) struct StatusReader {
    line: Zeroizing<[u8; 4096]>,
    used: usize,
    discard_line: bool,
    scratch: Zeroizing<[u8; 4096]>,
    failure: Option<GpgFailure>,
    insertion_requests: u8,
}

impl StatusReader {
    pub(crate) fn new() -> Self {
        Self {
            line: Zeroizing::new([0; 4096]),
            used: 0,
            discard_line: false,
            scratch: Zeroizing::new([0; 4096]),
            failure: None,
            insertion_requests: 0,
        }
    }

    pub(crate) fn repeated_insertion(&self) -> bool {
        self.insertion_requests >= 2
    }

    pub(crate) fn failure(&self) -> Option<GpgFailure> {
        self.failure
    }
    pub(crate) fn drain(
        &mut self,
        input: &mut impl Read,
        progress: &OperationProgress,
    ) -> io::Result<()> {
        for _ in 0..4 {
            match input.read(&mut *self.scratch) {
                Ok(0) => break,
                Ok(count) => {
                    // Process bytewise so no second copy of diagnostics is allocated.
                    for index in 0..count {
                        let byte = self.scratch[index];
                        self.push(byte, progress);
                        self.scratch[index] = 0;
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    fn push(&mut self, byte: u8, progress: &OperationProgress) {
        if byte == b'\n' {
            if !self.discard_line {
                let line = &self.line[..self.used];
                record_codes(line, progress);
                if let Some((status, card_event, failure)) = decode(line) {
                    if let Some(status) = status {
                        progress.update(status);
                    }
                    if let Some(event) = card_event {
                        match event {
                            CardEvent::InsertionRequested => {
                                self.insertion_requests = self.insertion_requests.saturating_add(1);
                            }
                            CardEvent::CardDetected if !self.repeated_insertion() => {
                                self.insertion_requests = 0;
                            }
                            _ => {}
                        }
                        progress.observe_card(event);
                    }
                    if let Some(failure) = failure {
                        self.failure.get_or_insert(failure);
                    }
                }
            }
            self.line[..self.used].fill(0);
            self.used = 0;
            self.discard_line = false;
        } else if !self.discard_line {
            if self.used == self.line.len() {
                self.line.fill(0);
                self.used = 0;
                self.discard_line = true;
            } else {
                self.line[self.used] = byte;
                self.used += 1;
            }
        }
    }
}

// Never interpret other numeric tokens (notably NO_SECKEY key IDs) as diagnostics.
fn record_codes(line: &[u8], progress: &OperationProgress) {
    let Some(payload) = line.strip_prefix(b"[GNUPG:] ") else {
        return;
    };
    let mut fields = payload
        .split(|byte| byte.is_ascii_whitespace())
        .filter(|part| !part.is_empty());
    let Some(tag) = fields.next() else { return };
    let value = match tag {
        b"ERROR" | b"FAILURE" => fields.nth(1),
        b"INV_RECP" => fields.next().filter(|_| fields.next().is_some()),
        _ => return,
    };
    let Some(value) = value.filter(|v| v.len() <= 10 && is_number(v)) else {
        return;
    };
    let Some(code) = std::str::from_utf8(value)
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
    else {
        return;
    };
    progress.update_codes(|codes| match tag {
        b"ERROR" => {
            codes.error.get_or_insert(code);
        }
        b"FAILURE" => {
            codes.failure.get_or_insert(code);
        }
        _ => {
            if let Ok(reason) = u8::try_from(code) {
                codes.recipient_reason.get_or_insert(reason);
            }
        }
    });
}

fn decode(
    line: &[u8],
) -> Option<(
    Option<OperationStatus>,
    Option<CardEvent>,
    Option<GpgFailure>,
)> {
    let payload = line.strip_prefix(b"[GNUPG:] ")?;
    let mut fields = payload
        .split(|byte| byte.is_ascii_whitespace())
        .filter(|part| !part.is_empty());
    match fields.next()? {
        b"PINENTRY_LAUNCHED" if fields.next().is_some() => {
            Some((Some(PINENTRY), Some(CardEvent::PinentryOpened), None))
        }
        b"CARDCTRL" => match fields.next()? {
            b"1" => Some((Some(INSERT_CARD), Some(CardEvent::InsertionRequested), None)),
            b"3" => Some((Some(UNLOCKING), Some(CardEvent::CardDetected), None)),
            b"4" => Some((Some(INSERT_CARD), Some(CardEvent::NoCardAvailable), None)),
            b"5" => Some((Some(INSERT_CARD), Some(CardEvent::NoReaderAvailable), None)),
            _ => None,
        },
        b"PROGRESS" => {
            let operation = fields.next()?;
            let character = fields.next()?;
            let current = fields.next()?;
            let total = fields.next()?;
            if character.len() != 1 || !is_number(current) || !is_number(total) {
                return None;
            }
            match operation {
                b"card_busy" => Some((Some(CARD_BUSY), Some(CardEvent::CardBusy), None)),
                b"scd_locked" => Some((Some(AGENT_BUSY), Some(CardEvent::AgentBusy), None)),
                _ => None,
            }
        }
        b"BEGIN_DECRYPTION" | b"DECRYPTION_OKAY" => Some((Some(DECRYPTING), None, None)),
        b"NO_SECKEY" if fields.next().is_some() => {
            Some((None, None, Some(GpgFailure::MissingSecretKey)))
        }
        b"INV_RECP" if fields.next().is_some() && fields.next().is_some() => {
            Some((None, None, Some(GpgFailure::RecipientUnavailable)))
        }
        b"NO_RECP" if fields.next().is_some() => {
            Some((None, None, Some(GpgFailure::RecipientUnavailable)))
        }
        _ => None,
    }
}

fn is_number(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_diagnostics_metadata_and_malformed_status_lines() {
        for line in [
            &b"secret diagnostic text"[..],
            b"[GNUPG:] USERID_HINT fingerprint private@example.test",
            b"[GNUPG:] PLAINTEXT 62 0 private-filename",
            b"[GNUPG:] PROGRESS card_busy",
            b"[GNUPG:] PROGRESS card_busy w invalid 0",
            b"[GNUPG:] PINENTRY_LAUNCHED",
            b"prefix [GNUPG:] PROGRESS card_busy w 0 0",
        ] {
            assert!(decode(line).is_none());
        }
    }

    #[test]
    fn diagnostic_codes_ignore_identifiers_malformed_and_overflowing_fields() {
        let progress = OperationProgress::new(UNLOCKING);
        let mut reader = StatusReader::new();
        for line in [
            "[GNUPG:] NO_SECKEY 1234567890123456",
            "[GNUPG:] USERID_HINT 123 456",
            "[GNUPG:] ERROR private-location 4294967296",
            "[GNUPG:] ERROR private-location +22",
            "[GNUPG:] FAILURE location 42junk",
            "untrusted [GNUPG:] ERROR location 22",
            "[GNUPG:] INV_RECP 256 user@example.invalid",
            "[GNUPG:] INV_RECP 3",
        ] {
            reader.drain(&mut line.as_bytes(), &progress).unwrap();
            reader.push(b'\n', &progress);
        }
        assert_eq!(progress.gpg_codes(), crate::GpgCodes::default());
        reader
            .drain(&mut &b"[GNUPG:] ERROR private-location 12"[..], &progress)
            .unwrap();
        assert_eq!(progress.gpg_codes().error, None);
        reader
            .drain(
                &mut &b"3 private text\n[GNUPG:] ERROR later 456\n"[..],
                &progress,
            )
            .unwrap();
        assert_eq!(progress.gpg_codes().error, Some(123));
    }

    #[test]
    fn handles_split_lines_and_drops_entire_oversized_lines() {
        let progress = OperationProgress::new(UNLOCKING);
        let mut reader = StatusReader::new();
        for &byte in b"[GNUPG:] PINENTRY_" {
            reader.push(byte, &progress);
        }
        assert_eq!(progress.snapshot(), UNLOCKING);
        for &byte in b"LAUNCHED 123 metadata-to-ignore\r\n" {
            reader.push(byte, &progress);
        }
        assert_eq!(progress.snapshot(), PINENTRY);
        for _ in 0..8192 {
            reader.push(b'x', &progress);
        }
        for &byte in b"[GNUPG:] PROGRESS card_busy w 0 0\n" {
            reader.push(byte, &progress);
        }
        assert_eq!(progress.snapshot(), PINENTRY);
        assert_eq!(reader.used, 0);
        assert!(reader.line.iter().all(|byte| *byte == 0));
        for &byte in b"[GNUPG:] PROGRESS card_busy w 0 0\n" {
            reader.push(byte, &progress);
        }
        assert_eq!(progress.snapshot(), CARD_BUSY);
        for &byte in b"[GNUPG:] CARDCTRL 1 ignored-serial\n" {
            reader.push(byte, &progress);
        }
        assert_eq!(progress.snapshot(), INSERT_CARD);
        for &byte in b"[GNUPG:] CARDCTRL 3 ignored-serial\n" {
            reader.push(byte, &progress);
        }
        assert_eq!(progress.snapshot(), UNLOCKING);
    }

    #[test]
    fn classifies_missing_secret_and_unusable_recipient_statuses() {
        assert_eq!(
            decode(b"[GNUPG:] NO_SECKEY DEADBEEF12345678"),
            Some((None, None, Some(GpgFailure::MissingSecretKey)))
        );
        assert_eq!(
            decode(b"[GNUPG:] INV_RECP 1 missing@example.test"),
            Some((None, None, Some(GpgFailure::RecipientUnavailable)))
        );
        assert_eq!(
            decode(b"[GNUPG:] NO_RECP 0"),
            Some((None, None, Some(GpgFailure::RecipientUnavailable)))
        );
        assert!(decode(b"[GNUPG:] NO_SECKEY").is_none());
    }
}
