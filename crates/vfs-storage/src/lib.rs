//! Validated entry names, storage paths, and entry types.
//!
//! An [`EntryName`] identifies a single component of a [`StoragePath`].
//! Parsing and joining paths do not access the filesystem.
//!
//! An [`EntryType`] identifies a type by its namespace and name.
//! An [`EntryTypeRegistry`] records which types inherit from one another.

mod address;
mod entry_type;

pub use address::{
    EntryName, EntryNameError, MAX_ENTRY_NAME_BYTES, MAX_PATH_BYTES, StoragePath, StoragePathError,
};
pub use entry_type::{
    EntryType, EntryTypeError, EntryTypeRegistry, EntryTypeRegistryBuilder, EntryTypeRegistryError,
    MAX_ENTRY_TYPE_BYTES,
};
