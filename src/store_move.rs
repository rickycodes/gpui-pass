use super::*;

impl Store {
    /// Atomically move a ciphertext without replacement after validating its revision and policies.
    pub(crate) fn move_entry_if_unchanged(
        &self,
        source: &Entry,
        destination: &Entry,
        expected: &EntryRevision,
        source_policy: &RecipientPolicy,
        destination_policy: &RecipientPolicy,
    ) -> Result<(), Error> {
        #[cfg(unix)]
        {
            use rustix::{
                fs::{Mode, RenameFlags, openat, renameat_with},
                io::Errno,
            };
            use std::os::unix::fs::MetadataExt;
            use store_access::ParentMode;

            if source == destination {
                return Err(Error::InvalidEntry);
            }
            let _process_lock = ENTRY_WRITE_SERIALIZER
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let (first, second) = if source.relative_file() < destination.relative_file() {
                (source, destination)
            } else {
                (destination, source)
            };
            let _first_lock = self.acquire_entry_write_lock(first)?;
            let _second_lock = self.acquire_entry_write_lock(second)?;

            let source_parent = self.walk_entry_parent(source, ParentMode::Existing, drop)?;
            let source_file = File::from(
                openat(
                    source_parent.directory(),
                    source_parent.name,
                    READ_FILE_FLAGS,
                    Mode::empty(),
                )
                .map_err(store_access::entry_access_error)?,
            );
            let metadata = source_file.metadata()?;
            if !metadata.is_file() || metadata.nlink() != 1 {
                return Err(Error::InvalidEntry);
            }
            if EntryRevision::from_file(&source_file)? != *expected {
                return Err(Error::EntryConflict);
            }

            let destination_parent =
                self.walk_entry_parent(destination, ParentMode::CreateMissing, drop)?;
            if self.recipients_for_entry(source)? != *source_policy
                || self.recipients_for_entry(destination)? != *destination_policy
            {
                return Err(Error::RecipientPolicyChanged);
            }
            match renameat_with(
                source_parent.directory(),
                source_parent.name,
                destination_parent.directory(),
                destination_parent.name,
                RenameFlags::NOREPLACE,
            ) {
                Ok(()) => {}
                Err(Errno::EXIST) => return Err(Error::EntryAlreadyExists),
                Err(Errno::NOENT) => return Err(Error::EntryNotFound),
                Err(error) => return Err(Error::Io(error.into())),
            }
            if source_parent.directory().sync_all().is_err()
                || destination_parent.directory().sync_all().is_err()
            {
                return Err(Error::MoveIncomplete);
            }
            Ok(())
        }
        #[cfg(not(unix))]
        {
            let _ = (
                source,
                destination,
                expected,
                source_policy,
                destination_policy,
            );
            Err(Error::UnsupportedPlatform)
        }
    }
}
