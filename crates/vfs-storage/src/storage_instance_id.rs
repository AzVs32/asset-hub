/// A global identifier shared by all mounts of one storage instance.
///
/// Use [`Self::new`] when creating an instance. When reopening it or adding
/// another mount, reuse the saved ID. Both `try_from` and `str::parse` restore
/// the ID from its text representation and reject invalid input.
///
/// # Examples
///
/// ```
/// use vfs_storage::StorageInstanceId;
///
/// let id = StorageInstanceId::new();
/// let saved = id.to_string();
/// assert_eq!(saved.parse::<StorageInstanceId>()?, id);
/// # Ok::<(), ah_id::InvalidIdError>(())
/// ```
#[derive(ah_id::Id, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[ah_id(generate, display, parse)]
pub struct StorageInstanceId(ah_id::NanoId);
