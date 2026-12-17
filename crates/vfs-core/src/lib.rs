//! Paths in the virtual filesystem namespace.
//!
//! A [`VirtualPath`] starts at the virtual root. A [`vfs_storage::StoragePath`]
//! is relative to a storage instance. Both use [`vfs_storage::PathSegment`]
//! for individual names.

mod virtual_path;

pub use virtual_path::{VirtualPath, VirtualPathError};
