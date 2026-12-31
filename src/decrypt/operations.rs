use super::*;

fn same_recipient_set(first: &[String], second: &[String]) -> bool {
    first.iter().all(|recipient| second.contains(recipient))
        && second.iter().all(|recipient| first.contains(recipient))
}

impl Gpg {
    pub fn decrypt(
        &self,
        store: &Store,
        entry: &Entry,
        cancel: &Cancellation,
    ) -> Result<Secret, Error> {
        self.decrypt_with_progress(store, entry, cancel, &OperationProgress::new(UNLOCKING))
    }

    pub fn decrypt_with_progress(
        &self,
        store: &Store,
        entry: &Entry,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<Secret, Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        progress.update(UNLOCKING);
        self.decrypt_file(store.open_entry(entry)?, cancel, progress)
    }

    /// Capture the revision of the file actually decrypted, rejecting changes during unlock.
    pub fn decrypt_with_revision(
        &self,
        store: &Store,
        entry: &Entry,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<(Secret, EntryRevision), Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let file = store.open_entry(entry)?;
        let revision = EntryRevision::from_file(&file)?;
        progress.update(UNLOCKING);
        let secret = self.decrypt_file(file, cancel, progress)?;
        store.check_revision(entry, &revision)?;
        Ok((secret, revision))
    }

    /// Move or duplicate an entry, never replacing an existing destination.
    /// Returns whether the destination was re-encrypted for a different recipient set.
    pub fn transfer_entry(
        &self,
        kind: EntryTransfer,
        store: &Store,
        source: &Entry,
        destination: &Entry,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<bool, Error> {
        #[cfg(unix)]
        {
            if source == destination {
                return Err(Error::InvalidEntry);
            }
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let revision = store.entry_revision(source)?;
            let source_policy = self.recipient_policy(store, source)?;
            let destination_policy = self.recipient_policy(store, destination)?;
            let matching =
                same_recipient_set(&source_policy.recipients, &destination_policy.recipients);
            let validate_copy = || {
                store.check_revision(source, &revision)?;
                if store.recipients_for_entry(source)? != source_policy {
                    return Err(Error::RecipientPolicyChanged);
                }
                if cancel.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                Ok(())
            };
            if matching {
                if kind == EntryTransfer::Duplicate {
                    let file = store.open_entry(source)?;
                    if EntryRevision::from_file(&file)? != revision {
                        return Err(Error::EntryConflict);
                    }
                    let len = file.metadata()?.len();
                    store.write_entry(
                        destination,
                        None,
                        &destination_policy,
                        file.take(len),
                        validate_copy,
                    )?;
                    return Ok(false);
                }
                store.move_entry_if_unchanged(
                    source,
                    destination,
                    &revision,
                    &source_policy,
                    &destination_policy,
                )?;
                store.remove_empty_entry_parent_directories(source);
                return Ok(false);
            }

            let (secret, decrypted_revision) =
                self.decrypt_with_revision(store, source, cancel, progress)?;
            if decrypted_revision != revision {
                return Err(Error::EntryConflict);
            }
            if self.recipient_policy(store, source)? != source_policy
                || self.recipient_policy(store, destination)? != destination_policy
            {
                return Err(Error::RecipientPolicyChanged);
            }
            let ciphertext = self.encrypt_secret(
                &secret,
                &destination_policy.recipients,
                cancel,
                progress,
                false,
            )?;
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            if kind == EntryTransfer::Duplicate {
                store.write_entry(
                    destination,
                    None,
                    &destination_policy,
                    ciphertext.as_slice(),
                    validate_copy,
                )?;
                return Ok(true);
            }
            store.create_entry(destination, &ciphertext, &destination_policy)?;
            store
                .remove_entry_if_unchanged(source, &revision)
                .map_err(|_| Error::MoveIncomplete)?;
            store.remove_empty_entry_parent_directories(source);
            Ok(true)
        }
        #[cfg(not(unix))]
        {
            let _ = (kind, store, source, destination, cancel, progress);
            Err(Error::UnsupportedPlatform)
        }
    }

    pub fn generate_entry(
        &self,
        store: &Store,
        entry: &Entry,
        options: GeneratorOptions,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<Secret, Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let secret = generate_memorable_password(options)?;
        self.encrypt_new_entry(store, entry, &secret, cancel, progress)?;
        Ok(secret)
    }

    pub fn generate_pass_default_entry(
        &self,
        store: &Store,
        entry: &Entry,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<Secret, Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let secret = crate::generate_pass_default_password()?;
        self.encrypt_new_entry(store, entry, &secret, cancel, progress)?;
        Ok(secret)
    }

    /// Encrypt caller-provided text exactly as supplied and create a new entry.
    pub fn create_entry(
        &self,
        store: &Store,
        entry: &Entry,
        secret: &Secret,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<(), Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let policy = self.recipient_policy(store, entry)?;
        let ciphertext =
            self.encrypt_secret(secret, &policy.recipients, cancel, progress, false)?;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        store.create_entry(entry, &ciphertext, &policy)
    }

    pub fn update_entry(
        &self,
        store: &Store,
        entry: &Entry,
        secret: &Secret,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<(), Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let revision = store.entry_revision(entry)?;
        self.update_entry_if_unchanged(store, entry, secret, &revision, cancel, progress)
            .map(drop)
    }

    /// Return the revision of the file published by this update.
    pub fn update_entry_if_unchanged(
        &self,
        store: &Store,
        entry: &Entry,
        secret: &Secret,
        expected: &EntryRevision,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<EntryRevision, Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        store.check_revision(entry, expected)?;
        let policy = self.recipient_policy(store, entry)?;
        let ciphertext =
            self.encrypt_secret(secret, &policy.recipients, cancel, progress, false)?;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        store.replace_entry(entry, &ciphertext, expected, &policy)
    }

    /// Replace an entry with a generated password after verifying its revision.
    /// Generated entries retain pass's trailing-newline format.
    pub fn update_generated_entry_if_unchanged(
        &self,
        store: &Store,
        entry: &Entry,
        secret: &Secret,
        expected: &EntryRevision,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<(), Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        store.check_revision(entry, expected)?;
        let policy = self.recipient_policy(store, entry)?;
        let ciphertext = self.encrypt_secret(secret, &policy.recipients, cancel, progress, true)?;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        store
            .replace_entry(entry, &ciphertext, expected, &policy)
            .map(drop)
    }

    pub(crate) fn encrypt_new_entry(
        &self,
        store: &Store,
        entry: &Entry,
        secret: &Secret,
        cancel: &Cancellation,
        progress: &OperationProgress,
    ) -> Result<(), Error> {
        let policy = self.recipient_policy(store, entry)?;
        let ciphertext = self.encrypt_secret(secret, &policy.recipients, cancel, progress, true)?;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        store.create_entry(entry, &ciphertext, &policy)
    }
}
