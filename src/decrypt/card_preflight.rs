use super::*;
use std::io::Seek;

const PREFLIGHT_TIMEOUT: Duration = Duration::from_secs(3);
const METADATA_LIMIT: usize = 256 * 1024;

impl Gpg {
    pub(super) fn check_card_before_decrypt(
        &self,
        encrypted: &mut File,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<(), Error> {
        let started = Instant::now();
        let budget = PREFLIGHT_TIMEOUT.min(self.timeout);
        let query = |args: &[&str], input: Stdio| {
            let remaining = budget
                .checked_sub(started.elapsed())?
                .min(Duration::from_secs(1));
            if cancel.is_cancelled() {
                return None;
            }
            let child = Command::new(&self.executable)
                .args(GPG_BASE_ARGS)
                .args(["--pinentry-mode", "error"])
                .args(args)
                .stdin(input)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .ok()?;
            let output =
                child_io::collect_gpg_output(child, &[], remaining, METADATA_LIMIT, Some(cancel))
                    .ok()?;
            output.status.success().then_some(output.stdout)
        };

        // `all` forces a reader rescan. Never infer a card dependency from USB
        // presence or .gpg-id: existing ciphertext may use different recipients.
        progress.update(crate::OperationStatus::working(
            "status-check-security-key",
            "status-refreshing-readers",
        ));
        let status = query(&["--with-colons", "--card-status", "all"], Stdio::null());
        progress.update(UNLOCKING);
        if status.as_ref().is_some_and(|output| {
            // GnuPG may put Reader and AID on the same colon-delimited line.
            output
                .windows(5)
                .any(|field| field.starts_with(b"AID:") && field[4].is_ascii_hexdigit())
        }) {
            return Ok(());
        }
        // The duplicated descriptor shares its offset with the pinned entry.
        // Rewind even on failure before letting normal decryption proceed.
        let recipients = query(
            &[
                "--list-only",
                "--status-fd=1",
                "--output",
                "/dev/null",
                "--yes",
                "--decrypt",
            ],
            encrypted.try_clone()?.into(),
        );
        encrypted.rewind()?;
        let Some(recipients) = recipients else {
            return Ok(());
        };
        let Some(keys) = query(&["--with-colons", "--list-secret-keys"], Stdio::null()) else {
            return Ok(());
        };
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if requires_card(&recipients, &keys) {
            return Err(Error::CardNotReady);
        }
        Ok(())
    }
}

// Only positive matches to card stubs count. Hidden recipients, software
// keys and ambiguous metadata stay on the usual GnuPG path.
fn requires_card(status: &[u8], keys: &[u8]) -> bool {
    let mut recipients = Vec::new();
    for line in status.split(|&b| b == b'\n') {
        let Some(record) = line.strip_prefix(b"[GNUPG:] ENC_TO ") else {
            continue;
        };
        let id = record.split(|&b| b == b' ').next().unwrap_or_default();
        if id.len() != 16
            || !id.iter().all(u8::is_ascii_hexdigit)
            || id == b"0000000000000000"
            || recipients.len() >= 64
        {
            return false;
        }
        recipients.push(id);
    }
    let mut card = false;
    for line in keys.split(|&b| b == b'\n') {
        let mut fields = line.split(|&b| b == b':');
        if !matches!(fields.next(), Some(b"sec" | b"ssb")) {
            continue;
        }
        let Some(id) = fields.nth(3) else { continue };
        if !recipients.contains(&id) {
            continue;
        }
        // GnuPG --with-colons field 15: '+' local, '#' missing, hex serial on card.
        match fields.nth(9) {
            Some(b"#") => continue,
            Some(serial) if !serial.is_empty() && serial.iter().all(u8::is_ascii_hexdigit) => {
                card = true
            }
            _ => return false,
        }
    }
    card
}
