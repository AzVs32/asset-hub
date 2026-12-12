//! Entry metadata whose shape excludes file-size fields on non-files.
use super::{ContractViolation, Failure, MutationBinding, Operation, StorageError, StoragePath};
use getset::{CopyGetters, Getters};
use std::time::SystemTime;
use thiserror::Error;

/// Entry category with size metadata confined to regular files.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum EntryType {
    /// An adapter may omit a file's size when the backend cannot provide it.
    #[non_exhaustive]
    File {
        /// Byte length if known at observation time.
        size: Option<u64>,
    },
    /// A directory of child entries.
    Directory,
    /// A symbolic link, independent of its target.
    Symlink,
    /// A backend-specific entry outside the portable categories.
    Other,
}
impl EntryType {
    /// Compare only the entry category. A file's size can change between
    /// observations or be unknown to one of the observers.
    pub fn same_kind(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }

    /// Whether the entry is a regular file, regardless of known size.
    pub fn is_file(self) -> bool {
        matches!(self, Self::File { .. })
    }

    /// Whether the entry is a directory.
    pub fn is_directory(self) -> bool {
        self == Self::Directory
    }

    /// Whether the entry is a symbolic link.
    pub fn is_symlink(self) -> bool {
        self == Self::Symlink
    }

    /// Construct file metadata; omitted size denotes an unknown size.
    pub fn file(size: Option<u64>) -> Self {
        Self::File { size }
    }
}

/// Reasons metadata cannot describe the selected address.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum EntryError {
    /// Only a directory can represent the root.
    #[error("the backend root must be a directory")]
    RootNotDirectory,
}
/// Metadata describes the selected entry. The backend root is always a directory.
/// The canonical address lets metadata identify its entry independently of a
/// directory page, at the cost of repeating the directory prefix in a listing.
/// Native timestamp encodings are converted at the adapter boundary. Metadata
/// from separate operations need not describe the same backend revision.
#[derive(Clone, Debug, Eq, PartialEq, Getters, CopyGetters)]
pub struct Entry {
    /// The canonical address of the selected entry.
    #[getset(get = "pub")]
    path: StoragePath,
    /// Category and any available file size.
    #[getset(get_copy = "pub")]
    entry_type: EntryType,
    /// Last modification time when known.
    #[getset(get_copy = "pub")]
    modified: Option<SystemTime>,
}

impl Entry {
    /// Move out the address, type and modification time.
    pub fn into_parts(self) -> (StoragePath, EntryType, Option<SystemTime>) {
        (self.path, self.entry_type, self.modified)
    }

    /// Fail if the backend root is described as anything except a directory.
    pub fn new(
        path: StoragePath,
        entry_type: EntryType,
        modified: Option<SystemTime>,
    ) -> Result<Self, EntryError> {
        if path.is_root() && entry_type != EntryType::Directory {
            return Err(EntryError::RootNotDirectory);
        }
        Ok(Self {
            path,
            entry_type,
            modified,
        })
    }
}

/// A success response bound to a canonical operation. Capture this before
/// dispatch, using the resolver's observations, never the response itself.
/// Address and category checks cannot prove object identity or freshness.
#[derive(Clone, Debug)]
pub struct EntryExpectation {
    operation: Operation,
    path: StoragePath,
    kind: Option<EntryType>,
}

impl EntryExpectation {
    /// Stat must describe the observed entry. Size and timestamps may change.
    pub fn for_stat(observed: &Entry) -> Self {
        Self {
            operation: Operation::Stat,
            path: observed.path.clone(),
            kind: Some(observed.entry_type),
        }
    }

    /// A committed write returns a regular file at the publication address.
    pub fn for_write(path: StoragePath) -> Self {
        Self {
            operation: Operation::Write,
            path,
            kind: Some(EntryType::file(None)),
        }
    }

    /// Single-directory creation returns the requested directory.
    pub fn for_directory(path: StoragePath) -> Self {
        Self {
            operation: Operation::CreateDirectory,
            path,
            kind: Some(EntryType::Directory),
        }
    }

    /// Rename always reports the destination. Parent pinning allows a different
    /// source kind to win a race after the last check. Atomic slot binding does not.
    pub fn for_rename(
        destination: StoragePath,
        source: EntryType,
        binding: MutationBinding,
    ) -> Self {
        let kind = match binding {
            MutationBinding::ParentPinned => None,
            MutationBinding::FinalSlotAtomic => Some(source),
        };
        Self {
            operation: Operation::Rename,
            path: destination,
            kind,
        }
    }

    /// An invalid success after dispatch cannot establish rollback. Mutation
    /// failures carry an unknown outcome, while stat remains unchanged.
    pub fn validate(&self, entry: &Entry) -> Result<(), StorageError> {
        if entry.path != self.path
            || self
                .kind
                .is_some_and(|kind| !kind.same_kind(entry.entry_type))
        {
            return Err(StorageError::after_dispatch(
                self.operation,
                Failure::Contract(ContractViolation::InvalidEntry),
                None,
            ));
        }
        Ok(())
    }
}
