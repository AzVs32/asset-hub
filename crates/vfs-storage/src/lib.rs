//! Validated entry names, storage paths, and storage kinds.
//!
//! An [`EntryName`] identifies a single component of a [`StoragePath`].
//! Parsing and joining paths do not access the filesystem.
//!
//! A [`StorageKind`] identifies a storage kind by its namespace and name.
//! A [`StorageKindRegistry`] records built-in kinds and those declared by drivers.

mod address;
mod storage_kind;

pub use address::{
    EntryName, EntryNameError, MAX_ENTRY_NAME_BYTES, MAX_PATH_BYTES, StoragePath, StoragePathError,
};
pub use storage_kind::{
    MAX_STORAGE_KIND_BYTES, StorageKind, StorageKindError, StorageKindRegistry,
    StorageKindRegistryBuilder, StorageKindRegistryError,
};
