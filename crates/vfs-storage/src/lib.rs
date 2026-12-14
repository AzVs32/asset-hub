//! Validated entry names and paths relative to a storage root.
//!
//! An [`EntryName`] identifies a single component of a [`StoragePath`].
//! Parsing and joining paths do not access the filesystem.

mod address;

pub use address::{
    EntryName, EntryNameError, MAX_ENTRY_NAME_BYTES, MAX_PATH_BYTES, StoragePath, StoragePathError,
};
