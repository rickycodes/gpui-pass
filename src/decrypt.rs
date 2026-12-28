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

const GPG_BASE_ARGS: &[&str] = &[
    "--no-options",
    "--batch",
    "--no-tty",
    "--no-auto-key-retrieve",
    "--no-auto-key-import",
];

#[cfg(unix)]
const GPG_STREAM_ARGS: &[&str] = &["--output", "-", "--status-fd", "2"];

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
    card_preflight: bool,
}

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
mod card_preflight;
mod child_io;
mod encrypt;
mod operations;
mod plaintext;
mod unlock;
mod validation;
pub use unlock::UnlockPolicy;

impl Gpg {
    /// Refresh readers before decryption when USB sees a token but GnuPG has
    /// repeatedly failed to enumerate it. This is not a requirement to use a card.
    #[must_use]
    pub fn with_card_preflight(mut self, delayed: bool) -> Self {
        self.card_preflight = delayed;
        self
    }

    pub fn new(executable: impl AsRef<Path>) -> Result<Self, Error> {
        let executable = executable.as_ref();
        if !executable.is_absolute() || !executable.is_file() {
            return Err(Error::InvalidExecutable);
        }
        Ok(Self {
            executable: executable.to_owned(),
            timeout: Duration::from_secs(120),
            helper_delay: Duration::from_secs(2),
            card_preflight: false,
        })
    }
}

#[cfg(all(test, unix))]
mod tests;
