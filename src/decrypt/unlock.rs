use super::*;

/// Snapshot the recipient policy before locking. A later edit to .gpg-id must
/// not let a different key unlock the window.
pub struct UnlockPolicy(RecipientPolicy);

impl Store {
    pub fn unlock_policy(&self) -> Result<UnlockPolicy, Error> {
        self.root_recipient_policy().map(UnlockPolicy)
    }
}

impl Gpg {
    /// Prove decryption access without reading an entry or writing a challenge to disk.
    pub fn verify_access(&self, policy: &UnlockPolicy, cancel: &Cancellation) -> Result<(), Error> {
        self.verify_access_with_progress(policy, cancel, &OperationProgress::new(ENCRYPTING))
    }

    #[cfg(target_os = "linux")]
    pub fn verify_access_with_progress(
        &self,
        policy: &UnlockPolicy,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<(), Error> {
        use rustix::fs::{MemfdFlags, memfd_create};
        use std::io::Seek;

        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        self.verify_policy(&policy.0)?;
        let mut bytes = Zeroizing::new(vec![0u8; 32]);
        getrandom::fill(&mut bytes).map_err(|_| Error::RandomUnavailable)?;
        // Keep the challenge valid UTF-8 for the same bounded decrypt path as entries.
        for byte in bytes.iter_mut() {
            *byte = b'A' + (*byte & 31);
        }
        let challenge = Secret::from_bytes(bytes)?;
        let ciphertext =
            self.encrypt_secret(&challenge, &policy.0.recipients, cancel, progress, false)?;
        let mut file = File::from(
            memfd_create("gpui-pass-unlock", MemfdFlags::CLOEXEC).map_err(io::Error::from)?,
        );
        file.write_all(&ciphertext)?;
        file.rewind()?;
        let answer = self.decrypt_file(file, cancel, progress)?;
        if answer.expose() != challenge.expose() {
            return Err(Error::DecryptionFailed);
        }
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    pub fn verify_access_with_progress(
        &self,
        _: &UnlockPolicy,
        _: &Cancellation,
        _: &OperationProgress,
    ) -> Result<(), Error> {
        Err(Error::UnsupportedPlatform)
    }
}
