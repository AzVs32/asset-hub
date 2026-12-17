//! Validated path segments, storage paths, storage kinds, and storage instance IDs.
//!
//! A [`PathSegment`] represents one name in a path. A [`StoragePath`] is
//! relative to the root of a storage instance.
//! Parsing and joining paths do not access the filesystem. Drivers must
//! check each segment against the target filesystem's naming rules before
//! converting a VFS path to a native path.
//!
//! A [`StorageKind`] identifies a storage kind by its namespace and name.
//! A [`StorageKindRegistry`] records built-in kinds and those declared by drivers.
//!
//! A [`StorageInstanceId`] identifies one storage instance across all drivers.

mod path_segment;
mod storage_instance_id;
mod storage_kind;
mod storage_path;

/// Maximum length of a single [`PathSegment`] in UTF-8 bytes.
pub const MAX_PATH_SEGMENT_BYTES: usize = 2048;
/// Maximum length of a complete VFS path in UTF-8 bytes, including separators.
pub const MAX_PATH_BYTES: usize = 16_384;

/// Separates VFS path segments on every platform.
pub const PATH_SEPARATOR: char = '/';

pub use path_segment::{PathSegment, PathSegmentError};
pub use storage_instance_id::StorageInstanceId;
pub use storage_kind::{
    MAX_STORAGE_KIND_BYTES, StorageKind, StorageKindError, StorageKindRegistry,
    StorageKindRegistryBuilder, StorageKindRegistryError,
};
pub use storage_path::{StoragePath, StoragePathError};
