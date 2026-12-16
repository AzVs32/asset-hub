//! Entry types and their inheritance relationships.
//!
//! Each registered [`vfs_storage::StorageKind`] supplies the root of a separate
//! tree. Use [`EntryTypeRegistry::parent`] to find the immediate parent and
//! [`EntryTypeRegistry::storage_kind`] to find the storage kind at the root.

mod entry_type;

pub use entry_type::{
    EntryType, EntryTypeError, EntryTypeRegistry, EntryTypeRegistryBuilder, EntryTypeRegistryError,
    MAX_ENTRY_TYPE_BYTES,
};
