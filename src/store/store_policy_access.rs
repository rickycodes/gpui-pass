use super::*;

#[cfg(unix)]
struct PolicyFile {
    file: File,
    size: usize,
}

#[cfg(unix)]
impl PolicyFile {
    fn open(directory: &File, name: &str) -> Result<Option<Self>, Error> {
        use rustix::{
            fs::{Mode, openat},
            io::Errno,
        };
        use std::os::unix::fs::MetadataExt;

        let file = match openat(directory, name, READ_FILE_FLAGS, Mode::empty()) {
            Ok(fd) => File::from(fd),
            Err(Errno::NOENT) => return Ok(None),
            Err(_) => return Err(Error::InvalidRecipients),
        };
        let metadata = file.metadata()?;
        if !metadata.is_file()
            || metadata.nlink() != 1
            || metadata.len() > MAX_RECIPIENTS_BYTES as u64
        {
            return Err(Error::InvalidRecipients);
        }
        Ok(Some(Self {
            file,
            size: metadata.len() as usize,
        }))
    }

    fn read(self) -> Result<Vec<u8>, Error> {
        let mut bytes = Vec::with_capacity(self.size);
        self.file
            .take((MAX_RECIPIENTS_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::InvalidRecipients)?;
        if bytes.len() > MAX_RECIPIENTS_BYTES {
            return Err(Error::InvalidRecipients);
        }
        Ok(bytes)
    }
}

#[cfg(unix)]
fn create_policy_file(
    directory: &File,
    name: &str,
    write: impl FnOnce(&mut File) -> std::io::Result<()>,
) -> Result<(), Error> {
    use rustix::{
        fs::{AtFlags, Mode, OFlags, openat, unlinkat},
        io::Errno,
    };

    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let mut file = match openat(directory, name, flags, Mode::RUSR | Mode::WUSR) {
        Ok(fd) => File::from(fd),
        Err(Errno::EXIST) => return Err(Error::StoreNotEmpty),
        Err(error) => return Err(Error::Io(error.into())),
    };
    if let Err(error) = write(&mut file).and_then(|()| file.sync_all()) {
        let _ = unlinkat(directory, name, AtFlags::empty());
        return Err(Error::Io(error));
    }
    Ok(())
}

#[cfg(unix)]
fn write_initial_policy(
    directory: &File,
    contents: &[u8],
    signature: Option<&[u8]>,
) -> Result<(), Error> {
    use rustix::fs::{AtFlags, unlinkat};
    use std::os::unix::fs::PermissionsExt;

    create_policy_file(directory, GPG_ID_FILE, |file| {
        directory.set_permissions(fs::Permissions::from_mode(0o700))?;
        file.write_all(contents)
    })?;
    let result = signature
        .map(|bytes| {
            create_policy_file(directory, GPG_ID_SIGNATURE_FILE, |file| {
                file.write_all(bytes)
            })
        })
        .transpose();
    if let Err(error) = result {
        let _ = unlinkat(directory, GPG_ID_FILE, AtFlags::empty());
        return Err(error);
    }
    Ok(())
}

impl Store {
    /// Initialize an empty store. The callback receives the exact bytes written to `.gpg-id`.
    /// Return `Ok(None)` from the callback to create an unsigned policy.
    pub fn initialize(
        root: impl AsRef<Path>,
        recipients: &[String],
        sign: impl FnOnce(&[u8]) -> Result<Option<Vec<u8>>, Error>,
    ) -> Result<Self, Error> {
        #[cfg(unix)]
        {
            let contents = serialize_recipients(recipients)?;
            let signature = sign(contents.as_bytes())?;
            if signature
                .as_ref()
                .is_some_and(|bytes| bytes.is_empty() || bytes.len() > MAX_RECIPIENTS_BYTES)
            {
                return Err(Error::InvalidRecipientSignature);
            }
            let store = Self::open_initial_directory(root.as_ref())?;
            write_initial_policy(&store.directory, contents.as_bytes(), signature.as_deref())?;
            Ok(store)
        }
        #[cfg(not(unix))]
        {
            let _ = (root, recipients, sign);
            Err(Error::UnsupportedPlatform)
        }
    }

    pub fn has_root_recipient_policy(&self) -> Result<bool, Error> {
        #[cfg(unix)]
        {
            Ok(PolicyFile::open(&self.directory, GPG_ID_FILE)?.is_some())
        }
        #[cfg(not(unix))]
        Err(Error::UnsupportedPlatform)
    }

    pub(crate) fn recipients_for_entry(&self, entry: &Entry) -> Result<RecipientPolicy, Error> {
        self.recipient_policy_for(Some(entry))
    }

    pub(crate) fn root_recipient_policy(&self) -> Result<RecipientPolicy, Error> {
        self.recipient_policy_for(None)
    }

    fn recipient_policy_for(&self, entry: Option<&Entry>) -> Result<RecipientPolicy, Error> {
        if let Some(keys) = env::var_os("PASSWORD_STORE_KEY").filter(|value| !value.is_empty()) {
            return Ok(RecipientPolicy {
                recipients: parse_recipients(&keys.to_string_lossy())?,
                contents: None,
                signature: None,
                signing_keys: Vec::new(),
            });
        }
        #[cfg(unix)]
        {
            use store_access::ParentMode;

            let signing_keys = configured_signing_keys()?;
            let mut ancestors = Vec::new();
            let parent = entry
                .map(|entry| {
                    self.walk_entry_parent(entry, ParentMode::NearestExisting, |dir| {
                        ancestors.push(dir)
                    })
                })
                .transpose()?;
            let directories = parent
                .as_ref()
                .and_then(|parent| parent.directory.as_ref())
                .into_iter()
                .chain(ancestors.iter().rev())
                .chain(std::iter::once(self.directory.as_ref()));
            for directory in directories {
                let Some(config) = PolicyFile::open(directory, GPG_ID_FILE)? else {
                    continue;
                };
                // A detached signature declares a signed policy even without configured keys.
                let signature = PolicyFile::open(directory, GPG_ID_SIGNATURE_FILE)?
                    .map(PolicyFile::read)
                    .transpose()?;
                if !signing_keys.is_empty() && signature.is_none() {
                    return Err(Error::UnsignedRecipients);
                }
                if signing_keys.is_empty() && signature.is_some() {
                    return Err(Error::RecipientSignatureRequired);
                }
                let contents = config.read()?;
                let recipients_text =
                    std::str::from_utf8(&contents).map_err(|_| Error::InvalidRecipients)?;
                return Ok(RecipientPolicy {
                    recipients: parse_recipients(recipients_text)?,
                    contents: Some(contents),
                    signature,
                    signing_keys,
                });
            }
            Err(Error::MissingRecipients)
        }
        #[cfg(not(unix))]
        {
            let _ = entry;
            Err(Error::UnsupportedPlatform)
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn losing_initializer_leaves_the_winning_policy_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let first = Store::open_initial_directory(dir.path()).unwrap();
        let second = Store::open_initial_directory(dir.path()).unwrap();

        write_initial_policy(&first.directory, b"first\n", Some(b"first sig")).unwrap();
        assert!(matches!(
            write_initial_policy(&second.directory, b"second\n", Some(b"second sig")),
            Err(Error::StoreNotEmpty),
        ));
        assert_eq!(fs::read(dir.path().join(GPG_ID_FILE)).unwrap(), b"first\n");
        assert_eq!(
            fs::read(dir.path().join(GPG_ID_SIGNATURE_FILE)).unwrap(),
            b"first sig",
        );
    }

    #[test]
    fn signature_collision_rolls_back_only_the_new_recipient_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_initial_directory(dir.path()).unwrap();
        let signature = dir.path().join(GPG_ID_SIGNATURE_FILE);
        fs::write(&signature, b"existing signature").unwrap();

        assert!(matches!(
            write_initial_policy(&store.directory, b"new recipient\n", Some(b"new signature")),
            Err(Error::StoreNotEmpty),
        ));
        assert!(!dir.path().join(GPG_ID_FILE).exists());
        assert_eq!(fs::read(signature).unwrap(), b"existing signature");
    }
}
