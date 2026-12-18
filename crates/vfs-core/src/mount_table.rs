use crate::{Mount, MountId, VirtualPath};
use std::collections::{HashMap, hash_map::Entry};
use thiserror::Error;
use vfs_storage::{StoragePath, StoragePathError};

// Tips：双索引结构
//      `mounts` 保存完整的挂载对象
//      `mount_points` 作为辅助索引
/// A collection of mounts with unique IDs and unique virtual mount points.
///
/// Mounts may be nested and may share a storage instance. A root mount is
/// optional. Lookup and resolution operate entirely in memory.
///
/// # Examples
///
/// ```
/// use vfs_core::{Mount, MountTable, VirtualPath};
/// use vfs_storage::StorageInstanceId;
///
/// let mut table = MountTable::new();
/// let photos = Mount::builder()
///     .mount_point("/photos".parse()?)
///     .storage_id(StorageInstanceId::new())
///     .storage_path("public/images".parse()?)
///     .build();
/// let id = table.register(photos)?;
///
/// let file = VirtualPath::try_from("/photos/trip.jpg")?;
/// assert!(table.get_at(&file).is_none());
/// let (mount, path) = table.resolve(&file)?.ok_or("missing mount")?;
/// assert_eq!(mount.id(), id);
/// assert_eq!(path.as_str(), "public/images/trip.jpg");
///
/// table.remove(id);
/// assert!(table.resolve(&file)?.is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Default)]
pub struct MountTable {
    mounts: HashMap<MountId, Mount>,
    mount_points: HashMap<VirtualPath, MountId>,
}

impl MountTable {
    /// Creates an empty table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a mount and returns its ID.
    ///
    /// # Errors
    ///
    /// Returns [`MountTableError::DuplicateMountId`] if the ID is in use, or
    /// [`MountTableError::DuplicateMountPoint`] if the exact path is occupied.
    /// Either error leaves all registrations unchanged.
    pub fn register(&mut self, mount: Mount) -> Result<MountId, MountTableError> {
        let id = mount.id();

        let Entry::Vacant(slot) = self.mounts.entry(id) else {
            return Err(MountTableError::DuplicateMountId(id));
        };

        let point = mount.mount_point().clone();

        if self.mount_points.contains_key(&point) {
            return Err(MountTableError::DuplicateMountPoint(point));
        }

        self.mount_points.insert(point, id);
        slot.insert(mount);

        Ok(id)
    }

    /// Removes and returns the mount with this ID, or `None` for an unknown ID.
    /// Nested mounts remain registered. An ancestor can serve paths previously
    /// covered by the removed mount.
    pub fn remove(&mut self, id: MountId) -> Option<Mount> {
        let mount = self.mounts.remove(&id)?;

        let removed = self.mount_points.remove(mount.mount_point());

        debug_assert_eq!(removed, Some(id));

        Some(mount)
    }

    /// Borrows the mount with this ID, or returns `None` if it is unregistered.
    pub fn get(&self, id: MountId) -> Option<&Mount> {
        self.mounts.get(&id)
    }

    /// Returns the mount registered exactly at `point`, or `None`.
    /// Use [`Self::find_mount`] to include mounts on ancestor paths.
    pub fn get_at(&self, point: &VirtualPath) -> Option<&Mount> {
        let id = self.mount_points.get(point)?;

        self.get(*id)
    }

    /// Finds the longest mount point that matches whole segments of `path`.
    ///
    /// Checks the path itself first, then its ancestors up to `/`, regardless
    /// of registration order. Returns `None` if no mount covers the path.
    pub fn find_mount(&self, path: &VirtualPath) -> Option<&Mount> {
        let id = path
            .ancestor_strs()
            .find_map(|s| self.mount_points.get(s))?;

        self.get(*id)
    }

    /// Returns the [selected mount](Self::find_mount) and the resolved path
    /// relative to its storage instance, or `Ok(None)` if no mount matches.
    ///
    /// # Errors
    ///
    /// Propagates [`Mount::resolve`] errors, including [`StoragePathError::TooLong`],
    /// without retrying on a less specific mount.
    pub fn resolve(
        &self,
        path: &VirtualPath,
    ) -> Result<Option<(&Mount, StoragePath)>, StoragePathError> {
        let Some(mount) = self.find_mount(path) else {
            return Ok(None);
        };

        Ok(mount.resolve(path)?.map(|p| (mount, p)))
    }

    /// Borrows each registered mount once in unspecified order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Mount> {
        self.mounts.values()
    }
}

/// Conflicts detected by [`MountTable::register`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum MountTableError {
    /// A registered mount already uses this ID.
    #[error("mount ID already registered: {0}")]
    DuplicateMountId(MountId),

    /// A registered mount already occupies this exact virtual path.
    #[error("mount point already occupied: {0}")]
    DuplicateMountPoint(VirtualPath),
}
