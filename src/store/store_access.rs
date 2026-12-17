use super::*;

const MAX_ENTRIES: usize = 50_000;
const MAX_NODES: usize = 100_000;

#[cfg(unix)]
pub(super) enum ParentMode {
    Existing,
    CreateMissing,
    NearestExisting,
}

#[cfg(unix)]
pub(super) struct EntryParent<'a> {
    root: &'a File,
    pub(super) directory: Option<File>,
    pub(super) name: &'a std::ffi::OsStr,
}

#[cfg(unix)]
impl EntryParent<'_> {
    pub(super) fn directory(&self) -> &File {
        self.directory.as_ref().unwrap_or(self.root)
    }
}

#[cfg(unix)]
pub(super) fn entry_access_error(error: rustix::io::Errno) -> Error {
    if error == rustix::io::Errno::NOENT {
        Error::EntryNotFound
    } else {
        Error::InvalidEntry
    }
}

#[cfg(unix)]
fn open_child_directory(parent: &File, name: &std::ffi::OsStr) -> rustix::io::Result<File> {
    use rustix::fs::{Mode, openat};
    openat(parent, name, DIRECTORY_FLAGS, Mode::empty()).map(File::from)
}

#[cfg(unix)]
fn open_root_directory(path: &Path) -> Result<File, Error> {
    use rustix::fs::{Mode, open};
    open(path, DIRECTORY_FLAGS, Mode::empty())
        .map(File::from)
        .map_err(|error| Error::Io(error.into()))
}

#[derive(Clone)]
pub struct Store {
    pub(crate) root: PathBuf,
    pub(crate) directory: Arc<File>,
}

impl Store {
    #[cfg(unix)]
    pub fn open(root: impl AsRef<Path>) -> Result<Self, Error> {
        let root = fs::canonicalize(root)?;
        let directory = open_root_directory(&root)?;
        Ok(Self {
            root,
            directory: Arc::new(directory),
        })
    }

    #[cfg(not(unix))]
    pub fn open(_: impl AsRef<Path>) -> Result<Self, Error> {
        Err(Error::UnsupportedPlatform)
    }

    #[cfg(unix)]
    pub(super) fn walk_entry_parent<'a>(
        &'a self,
        entry: &'a Entry,
        mode: ParentMode,
        mut retain_ancestor: impl FnMut(File),
    ) -> Result<EntryParent<'a>, Error> {
        use rustix::{
            fs::{Mode, mkdirat},
            io::Errno,
        };

        let mut parts = entry.relative_file().components();
        let Some(Component::Normal(name)) = parts.next_back() else {
            return Err(Error::InvalidEntry);
        };
        if parts.clone().count() > MAX_DEPTH {
            return Err(Error::InvalidEntry);
        }
        let mut parent = EntryParent {
            root: &self.directory,
            directory: None,
            name,
        };
        for part in parts {
            let Component::Normal(name) = part else {
                return Err(Error::InvalidEntry);
            };
            let current = parent.directory();
            let child = match open_child_directory(current, name) {
                Ok(child) => child,
                Err(Errno::NOENT) => match mode {
                    ParentMode::Existing => return Err(Error::EntryNotFound),
                    ParentMode::NearestExisting => break,
                    ParentMode::CreateMissing => {
                        match mkdirat(current, name, Mode::RWXU) {
                            Ok(()) | Err(Errno::EXIST) => {}
                            Err(error) => return Err(Error::Io(error.into())),
                        }
                        open_child_directory(current, name).map_err(entry_access_error)?
                    }
                },
                Err(error) => return Err(entry_access_error(error)),
            };
            if let Some(previous) = parent.directory.replace(child) {
                retain_ancestor(previous);
            }
        }
        Ok(parent)
    }

    #[cfg(unix)]
    pub(super) fn open_initial_directory(root: &Path) -> Result<Self, Error> {
        use rustix::fs::Dir;
        use std::os::unix::fs::DirBuilderExt;

        let directory = match open_root_directory(root) {
            Ok(directory) => directory,
            Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(root)?;
                open_root_directory(root)?
            }
            Err(Error::Io(error))
                if matches!(error.kind(), std::io::ErrorKind::NotADirectory)
                    || error.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error()) =>
            {
                return Err(Error::InvalidEntry);
            }
            Err(error) => return Err(error),
        };
        for item in Dir::read_from(&directory).map_err(std::io::Error::from)? {
            let item = item.map_err(std::io::Error::from)?;
            if !matches!(item.file_name().to_bytes(), b"." | b"..") {
                return Err(Error::StoreNotEmpty);
            }
        }
        Ok(Self {
            root: fs::canonicalize(root)?,
            directory: Arc::new(directory),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Listing reads filenames only. Decryption always reopens through pinned directory handles.
    pub fn entries(&self) -> Result<Vec<Entry>, Error> {
        let mut entries = Vec::new();
        let mut nodes = 0;
        self.visit(&self.directory, Path::new(""), 0, &mut nodes, &mut entries)?;
        entries.sort_by_cached_key(|entry| (entry.name().to_lowercase(), entry.name().to_owned()));
        Ok(entries)
    }

    #[cfg(unix)]
    fn visit(
        &self,
        directory: &File,
        relative: &Path,
        depth: usize,
        nodes: &mut usize,
        entries: &mut Vec<Entry>,
    ) -> Result<(), Error> {
        use rustix::fs::{AtFlags, Dir, FileType, statat};
        use std::os::unix::ffi::OsStrExt;
        if depth > MAX_DEPTH {
            return Err(Error::StoreTooLarge);
        }
        for item in Dir::read_from(directory).map_err(std::io::Error::from)? {
            let item = item.map_err(std::io::Error::from)?;
            let name = std::ffi::OsStr::from_bytes(item.file_name().to_bytes());
            if name == "." || name == ".." || name == ".git" || name == ".extensions" {
                continue;
            }
            *nodes += 1;
            if *nodes > MAX_NODES {
                return Err(Error::StoreTooLarge);
            }
            let file_type = FileType::from_raw_mode(
                statat(directory, name, AtFlags::SYMLINK_NOFOLLOW)
                    .map_err(std::io::Error::from)?
                    .st_mode,
            );
            let path = relative.join(name);
            if file_type == FileType::Directory {
                let child =
                    open_child_directory(directory, name).map_err(|_| Error::InvalidEntry)?;
                self.visit(&child, &path, depth + 1, nodes, entries)?;
            } else if file_type == FileType::RegularFile
                && path.extension().is_some_and(|e| e == "gpg")
            {
                // Unsupported display names are omitted; raw paths never become markup or commands.
                if let Ok(entry) = Entry::from_relative_file(path) {
                    entries.push(entry);
                }
                if entries.len() > MAX_ENTRIES {
                    return Err(Error::StoreTooLarge);
                }
            }
        }
        Ok(())
    }

    #[cfg(not(unix))]
    fn visit(
        &self,
        _: &File,
        _: &Path,
        _: usize,
        _: &mut usize,
        _: &mut Vec<Entry>,
    ) -> Result<(), Error> {
        Err(Error::UnsupportedPlatform)
    }

    #[cfg(unix)]
    pub(crate) fn open_entry(&self, entry: &Entry) -> Result<File, Error> {
        use rustix::fs::{Mode, openat};
        use std::os::unix::fs::MetadataExt;

        let parent = self.walk_entry_parent(entry, ParentMode::Existing, drop)?;
        let file = File::from(
            openat(
                parent.directory(),
                parent.name,
                READ_FILE_FLAGS,
                Mode::empty(),
            )
            .map_err(entry_access_error)?,
        );
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(Error::InvalidEntry);
        }
        Ok(file)
    }

    #[cfg(not(unix))]
    pub(crate) fn open_entry(&self, _: &Entry) -> Result<File, Error> {
        Err(Error::UnsupportedPlatform)
    }
}
impl Store {
    #[cfg(unix)]
    pub(crate) fn remove_empty_entry_parent_directories(&self, entry: &Entry) {
        use rustix::fs::{AtFlags, unlinkat};
        use std::{ffi::OsString, path::Component};

        let mut parent = match self.directory.try_clone() {
            Ok(directory) => directory,
            Err(_) => return,
        };
        let mut ancestors = Vec::new();
        let Some(relative_parent) = entry.relative_file().parent() else {
            return;
        };
        for component in relative_parent.components() {
            let Component::Normal(name) = component else {
                return;
            };
            let child = match open_child_directory(&parent, name) {
                Ok(child) => child,
                Err(_) => return,
            };
            ancestors.push((parent, OsString::from(name)));
            parent = child;
        }
        for (parent, name) in ancestors.into_iter().rev() {
            if unlinkat(&parent, &name, AtFlags::REMOVEDIR).is_err() {
                break;
            }
        }
    }
}
