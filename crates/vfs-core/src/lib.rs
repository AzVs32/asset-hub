//! Paths and mounts in the virtual filesystem namespace.
//!
//! A [`VirtualPath`] starts at the virtual root. A [`vfs_storage::StoragePath`]
//! is relative to a storage instance. Both use [`vfs_storage::PathSegment`]
//! for individual names.
//!
//! A [`Mount`] maps a virtual mount point to a path within a storage instance.
//! Each mount has its own [`MountId`]. Mounts of the same instance share a
//! [`vfs_storage::StorageInstanceId`].
//!
//! [`MountTable::resolve`] selects the most specific mount for a virtual path
//! and returns that mount together with the path inside its storage instance.

mod mount;
mod mount_id;
mod mount_table;
mod virtual_path;

pub use mount::Mount;
pub use mount_id::MountId;
pub use mount_table::{MountTable, MountTableError};
pub use virtual_path::{VirtualPath, VirtualPathError};
