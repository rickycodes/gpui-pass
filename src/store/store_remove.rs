use super::*;

impl Store {
    /// Remove one regular encrypted entry without following links or traversing outside the store.
    pub fn remove_entry(&self, entry: &Entry) -> Result<(), Error> {
        self.remove_entry_with_revision(entry, None)
    }

    pub(crate) fn remove_entry_if_unchanged(
        &self,
        entry: &Entry,
        expected: &EntryRevision,
    ) -> Result<(), Error> {
        self.remove_entry_with_revision(entry, Some(expected))
    }

    fn remove_entry_with_revision(
        &self,
        entry: &Entry,
        expected: Option<&EntryRevision>,
    ) -> Result<(), Error> {
        #[cfg(unix)]
        {
            use rustix::fs::{AtFlags, FileType, Mode, openat, statat, unlinkat};
            use store_access::{ParentMode, entry_access_error};
            let _process_lock = ENTRY_WRITE_SERIALIZER
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let _interprocess_lock = self.acquire_entry_write_lock(entry)?;
            let parent = self.walk_entry_parent(entry, ParentMode::Existing, drop)?;
            let file_name = parent.name;
            let parent = parent.directory();
            let metadata =
                statat(parent, file_name, AtFlags::SYMLINK_NOFOLLOW).map_err(entry_access_error)?;
            if FileType::from_raw_mode(metadata.st_mode) != FileType::RegularFile {
                return Err(Error::InvalidEntry);
            }
            let file = File::from(
                openat(parent, file_name, READ_FILE_FLAGS, Mode::empty())
                    .map_err(|_| Error::InvalidEntry)?,
            );
            let file_metadata = file.metadata()?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if !file_metadata.is_file()
                    || file_metadata.nlink() != 1
                    || file_metadata.ino() != metadata.st_ino as u64
                    || file_metadata.dev() != metadata.st_dev as u64
                {
                    return Err(Error::InvalidEntry);
                }
            }
            if let Some(expected) = expected
                && EntryRevision::from_file(&file)? != *expected
            {
                return Err(Error::EntryConflict);
            }
            unlinkat(parent, file_name, AtFlags::empty()).map_err(entry_access_error)?;
            parent.sync_all().map_err(|_| Error::DeletionNotSynced)
        }
        #[cfg(not(unix))]
        {
            let _ = (entry, expected);
            Err(Error::UnsupportedPlatform)
        }
    }
}
