use crate::{MountId, VirtualPath};
use bon::Builder;
use getset::{CopyGetters, Getters};
use vfs_storage::{StorageInstanceId, StoragePath, StoragePathError};

/// Maps a virtual mount point to the root or a subdirectory of a storage instance.
///
/// [`Self::builder`] requires a mount point and a storage instance ID. It defaults
/// to a new [`MountId`] and [`StoragePath::root`]. Supply the saved ID when
/// restoring a mount. Equality and hashing include all fields.
///
/// # Examples
///
/// ```
/// use vfs_core::Mount;
/// use vfs_storage::StorageInstanceId;
///
/// let photos = Mount::builder()
///     .mount_point("/photos".parse()?)
///     .storage_id(StorageInstanceId::new())
///     .storage_path("public/images".parse()?)
///     .build();
///
/// let path = photos.resolve(&"/photos/trip/a.jpg".parse()?)?;
/// assert_eq!(path, Some("public/images/trip/a.jpg".parse()?));
/// assert_eq!(photos.resolve(&"/photos-old".parse()?)?, None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Builder, Getters, CopyGetters)]
pub struct Mount {
    /// The identifier of this mount.
    #[builder(default = MountId::new())]
    #[getset(get_copy = "pub")]
    id: MountId,
    /// The absolute path where the mount appears in the virtual namespace.
    #[getset(get = "pub")]
    mount_point: VirtualPath,
    /// The storage instance that serves this mount.
    #[getset(get_copy = "pub")]
    storage_id: StorageInstanceId,
    /// The path within the storage instance that corresponds to the mount point.
    #[builder(default = StoragePath::root())]
    #[getset(get = "pub")]
    storage_path: StoragePath,
}

impl Mount {
    /// Resolves a virtual path against this mount without accessing storage.
    ///
    /// An exact match returns the configured storage path. For descendants,
    /// the remaining segments are appended to that path. Paths outside the
    /// mount return `Ok(None)`. Matching respects whole path segments.
    ///
    /// # Errors
    ///
    /// Returns [`StoragePathError::TooLong`] if the resolved path exceeds
    /// [`vfs_storage::MAX_PATH_BYTES`] bytes.
    pub fn resolve(&self, path: &VirtualPath) -> Result<Option<StoragePath>, StoragePathError> {
        let Some(suffix) = path.strip_prefix(&self.mount_point) else {
            return Ok(None);
        };
        let relative = StoragePath::try_from(suffix)?;
        self.storage_path.join(&relative).map(Some)
    }
}
