use crate::Error;
use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

pub(crate) const MAX_DEPTH: usize = 32;
#[cfg(unix)]
pub(crate) static ENTRY_WRITE_SERIALIZER: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(unix)]
const DIRECTORY_FLAGS: rustix::fs::OFlags = rustix::fs::OFlags::RDONLY
    .union(rustix::fs::OFlags::DIRECTORY)
    .union(rustix::fs::OFlags::NOFOLLOW)
    .union(rustix::fs::OFlags::CLOEXEC);
#[cfg(unix)]
const READ_FILE_FLAGS: rustix::fs::OFlags = rustix::fs::OFlags::RDONLY
    .union(rustix::fs::OFlags::NOFOLLOW)
    .union(rustix::fs::OFlags::CLOEXEC)
    .union(rustix::fs::OFlags::NONBLOCK);

mod store_access;
mod store_entry;
mod store_move;
mod store_policy;
mod store_policy_access;
mod store_remove;
mod store_write;

pub use store_access::Store;
pub use store_entry::{ENTRY_SUFFIX, Entry, EntryRevision};
use store_policy::{GPG_ID_FILE, GPG_ID_SIGNATURE_FILE, parse_recipients, serialize_recipients};
pub(crate) use store_policy::{MAX_RECIPIENTS_BYTES, RecipientPolicy};
pub use store_policy::{configured_signing_keys, default_store_path};
