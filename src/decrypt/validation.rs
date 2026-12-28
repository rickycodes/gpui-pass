use super::child_io::{collect_gpg_output, wait_for_child};
use super::*;

#[cfg(unix)]
const SIGNATURE_VERIFY_TIMEOUT: Duration = Duration::from_secs(15);

#[cfg(unix)]
struct VerificationFile(PathBuf);

#[cfg(unix)]
impl VerificationFile {
    fn create(path: PathBuf, contents: &[u8]) -> io::Result<Self> {
        use std::os::unix::fs::OpenOptionsExt;

        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        let temporary = Self(path);
        file.write_all(contents)?;
        file.sync_all()?;
        Ok(temporary)
    }
}

#[cfg(unix)]
impl Drop for VerificationFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Gpg {
    pub fn validate_recipients(&self, recipients: &[String]) -> Result<(), Error> {
        if recipients.is_empty() {
            return Err(Error::MissingRecipients);
        }
        let mut command = Command::new(&self.executable);
        command
            .args(GPG_BASE_ARGS)
            .args(["--with-colons", "--list-keys"])
            .arg("--")
            .args(recipients)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let status = wait_for_child(
            command.spawn().map_err(|_| Error::InvalidExecutable)?,
            self.timeout,
        )
        .map_err(|error| {
            if error.kind() == io::ErrorKind::TimedOut {
                Error::TimedOut
            } else {
                Error::RecipientUnavailable
            }
        })?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::RecipientUnavailable)
        }
    }

    pub fn sign_detached(
        &self,
        contents: &[u8],
        signing_keys: &[String],
    ) -> Result<Vec<u8>, Error> {
        if signing_keys.is_empty() {
            return Err(Error::InvalidSigningKey);
        }
        let mut command = Command::new(&self.executable);
        command.args(GPG_BASE_ARGS).args([
            "--pinentry-mode",
            "ask",
            "--quiet",
            "--yes",
            "--output",
            "-",
        ]);
        for key in signing_keys {
            command.arg("--default-key").arg(key);
        }
        let child = command
            .arg("--detach-sign")
            .arg("--")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Error::SigningFailed)?;
        let output = collect_gpg_output(child, contents, self.timeout, MAX_RECIPIENTS_BYTES, None)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::TimedOut {
                    Error::TimedOut
                } else {
                    Error::SigningFailed
                }
            })?;
        if output.status.success() && !output.stdout.is_empty() {
            Ok(output.stdout)
        } else {
            Err(Error::SigningFailed)
        }
    }

    pub(crate) fn recipient_policy(
        &self,
        store: &Store,
        entry: &Entry,
    ) -> Result<RecipientPolicy, Error> {
        let policy = store.recipients_for_entry(entry)?;
        self.verify_policy(&policy)?;
        Ok(policy)
    }

    pub(super) fn verify_policy(&self, policy: &RecipientPolicy) -> Result<(), Error> {
        if let Some(signature) = &policy.signature {
            self.verify_recipient_signature(
                policy.contents.as_deref().ok_or(Error::InvalidRecipients)?,
                signature,
                &policy.signing_keys,
            )?;
        }
        Ok(())
    }

    #[cfg(unix)]
    fn verify_recipient_signature(
        &self,
        contents: &[u8],
        signature: &[u8],
        trusted_keys: &[String],
    ) -> Result<(), Error> {
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| Error::RandomUnavailable)?;
        let name = format!("gpui-pass-{:032x}", u128::from_be_bytes(random));
        let base = std::env::temp_dir().join(name);
        let signature = VerificationFile::create(base.with_extension("sig"), signature)?;
        let contents = VerificationFile::create(base.with_extension("data"), contents)?;

        let child = Command::new(&self.executable)
            .args(GPG_BASE_ARGS)
            .args(["--status-fd=1", "--verify"])
            .arg(&signature.0)
            .arg(&contents.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(Error::Io)?;
        let output = collect_gpg_output(
            child,
            &[],
            SIGNATURE_VERIFY_TIMEOUT,
            MAX_RECIPIENTS_BYTES,
            None,
        )
        .map_err(|error| match error.kind() {
            io::ErrorKind::TimedOut => Error::TimedOut,
            io::ErrorKind::InvalidData => Error::InvalidRecipientSignature,
            _ => Error::Io(error),
        })?;
        if !output.status.success() {
            return Err(Error::InvalidRecipientSignature);
        }
        let trusted = String::from_utf8_lossy(&output.stdout).lines().any(|line| {
            let Some(fields) = line.strip_prefix("[GNUPG:] VALIDSIG ") else {
                return false;
            };
            fields.split_whitespace().last().is_some_and(|fingerprint| {
                trusted_keys.iter().any(|trusted| trusted == fingerprint)
            })
        });
        if trusted {
            Ok(())
        } else {
            Err(Error::InvalidRecipientSignature)
        }
    }

    #[cfg(not(unix))]
    fn verify_recipient_signature(&self, _: &[u8], _: &[u8], _: &[String]) -> Result<(), Error> {
        Err(Error::UnsupportedPlatform)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};
    use tempfile::{TempDir, tempdir};

    fn fake_gpg(body: &str) -> (TempDir, Gpg) {
        let directory = tempdir().unwrap();
        let script = directory.path().join("gpg");
        fs::write(
            &script,
            format!("#!/usr/bin/python3\nimport sys, time\n{body}\n"),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        (directory, Gpg::new(script).unwrap())
    }

    #[test]
    fn recipient_validation_discards_diagnostics_and_times_out() {
        let (_directory, gpg) = fake_gpg(
            "sys.stdout.buffer.write(b'x' * 1000000)\nsys.stderr.buffer.write(b'y' * 1000000)",
        );
        assert!(gpg.validate_recipients(&["recipient".into()]).is_ok());

        let (_directory, gpg) = fake_gpg("sys.exit(2)");
        assert!(matches!(
            gpg.validate_recipients(&["missing@example.test".into()]),
            Err(Error::RecipientUnavailable)
        ));

        let (_directory, mut gpg) = fake_gpg("time.sleep(10)");
        gpg.timeout = Duration::from_millis(80);
        assert!(matches!(
            gpg.validate_recipients(&["recipient".into()]),
            Err(Error::TimedOut)
        ));
    }

    #[test]
    fn signing_deadline_covers_input_and_caps_signature_output() {
        let (_directory, gpg) =
            fake_gpg("sys.stdin.buffer.read()\nsys.stdout.buffer.write(b'x' * 65537)");
        assert!(matches!(
            gpg.sign_detached(b"policy", &["signing-key".into()]),
            Err(Error::SigningFailed)
        ));

        let (_directory, mut gpg) = fake_gpg("time.sleep(10)");
        gpg.timeout = Duration::from_millis(80);
        assert!(matches!(
            gpg.sign_detached(&vec![b'x'; MAX_RECIPIENTS_BYTES], &["signing-key".into()]),
            Err(Error::TimedOut)
        ));
    }

    #[test]
    fn signature_verification_caps_status_output() {
        let (_directory, gpg) = fake_gpg("sys.stdout.buffer.write(b'x' * 65537)");
        assert!(matches!(
            gpg.verify_recipient_signature(b"policy", b"signature", &["A".repeat(40)]),
            Err(Error::InvalidRecipientSignature)
        ));
    }
}
