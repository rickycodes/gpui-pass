use super::*;

const SIGNATURE_VERIFY_TIMEOUT: Duration = Duration::from_secs(15);
struct TemporaryFiles(Vec<PathBuf>);

impl Drop for TemporaryFiles {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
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
        let output = collect_gpg_output(child, contents, self.timeout, MAX_RECIPIENTS_BYTES)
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
        use std::os::unix::fs::OpenOptionsExt;

        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| Error::RandomUnavailable)?;
        let name = random
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let signature_path = std::env::temp_dir().join(format!("gpui-pass-{name}.sig"));
        let contents_path = std::env::temp_dir().join(format!("gpui-pass-{name}.data"));
        let mut temporary = TemporaryFiles(Vec::new());
        let mut signature_file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&signature_path)?;
        temporary.0.push(signature_path.clone());
        signature_file.write_all(signature)?;
        signature_file.sync_all()?;
        drop(signature_file);
        let mut contents_file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&contents_path)?;
        temporary.0.push(contents_path.clone());
        contents_file.write_all(contents)?;
        contents_file.sync_all()?;
        drop(contents_file);

        let child = Command::new(&self.executable)
            .args(GPG_BASE_ARGS)
            .args(["--status-fd=1", "--verify"])
            .arg(&signature_path)
            .arg(&contents_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(Error::Io)?;
        let output = collect_gpg_output(child, &[], SIGNATURE_VERIFY_TIMEOUT, MAX_RECIPIENTS_BYTES)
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
fn wait_for_child(child: Child, timeout: Duration) -> io::Result<std::process::ExitStatus> {
    let mut child = ChildGuard(child);
    let started = Instant::now();
    loop {
        if started.elapsed() >= timeout {
            return Err(io::ErrorKind::TimedOut.into());
        }
        if let Some(status) = child.0.try_wait()? {
            return Ok(status);
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(unix)]
fn collect_gpg_output(
    child: Child,
    input: &[u8],
    timeout: Duration,
    output_limit: usize,
) -> io::Result<std::process::Output> {
    use rustix::fs::{OFlags, fcntl_setfl};

    let mut child = ChildGuard(child);
    let mut stdin = Some(
        child
            .0
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("missing GnuPG stdin"))?,
    );
    let mut stdout = child
        .0
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("missing GnuPG stdout"))?;
    fcntl_setfl(stdin.as_ref().expect("stdin exists"), OFlags::NONBLOCK)
        .map_err(io::Error::from)?;
    fcntl_setfl(&stdout, OFlags::NONBLOCK).map_err(io::Error::from)?;

    let started = Instant::now();
    let mut written = 0;
    let mut output = Vec::new();
    let mut eof = false;
    loop {
        if started.elapsed() >= timeout {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let mut progress = false;
        if let Some(pipe) = stdin.as_mut() {
            if written < input.len() {
                let end = input.len().min(written + 8192);
                match pipe.write(&input[written..end]) {
                    Ok(0) => return Err(io::Error::new(io::ErrorKind::WriteZero, "GnuPG stdin")),
                    Ok(count) => {
                        written += count;
                        progress = true;
                    }
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                        ) => {}
                    Err(error) => return Err(error),
                }
            }
            if written == input.len() {
                stdin = None;
            }
        }
        if !eof {
            let mut chunk = [0; 8192];
            match stdout.read(&mut chunk) {
                Ok(0) => eof = true,
                Ok(count) => {
                    if output.len().saturating_add(count) > output_limit {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    output.extend_from_slice(&chunk[..count]);
                    progress = true;
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) => {}
                Err(error) => return Err(error),
            }
        }
        if let Some(status) = child.0.try_wait()? {
            if eof && stdin.is_none() {
                return Ok(std::process::Output {
                    status,
                    stdout: output,
                    stderr: Vec::new(),
                });
            }
        }
        if !progress {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(not(unix))]
fn collect_gpg_output(
    child: Child,
    _: &[u8],
    _: Duration,
    _: usize,
) -> io::Result<std::process::Output> {
    let _child = ChildGuard(child);
    Err(io::ErrorKind::Unsupported.into())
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
