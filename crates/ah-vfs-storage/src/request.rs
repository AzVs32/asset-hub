//! Validated requests and operation identities. Execution and streams live in ports.
use super::{EntryType, Rejection, StoragePath};
use getset::{CopyGetters, Getters};
use std::fmt;
use thiserror::Error;

/// The logical operation. Staging, commit, abort and cleanup of a write all
/// belong to `Write`. Ports track the phase and evidence for each attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Operation {
    /// Inspect entry metadata.
    Stat,
    /// Enumerate one directory page.
    List,
    /// Read a regular file.
    Read,
    /// Read a symbolic link itself.
    ReadLink,
    /// Stage and publish a complete file.
    Write,
    /// Create one directory.
    CreateDirectory,
    /// Remove one entry.
    Remove,
    /// Move an entry within the backend namespace.
    Rename,
    /// Read portable permissions.
    GetPermissions,
    /// Set portable permissions.
    SetPermissions,
    /// Enumerate extended attribute keys.
    ListXattrs,
    /// Read an extended attribute.
    GetXattr,
    /// Set an extended attribute.
    SetXattr,
    /// Remove an extended attribute.
    RemoveXattr,
}
impl Operation {
    /// Whether this operation reads or changes permissions or extended attributes.
    pub fn is_attribute(self) -> bool {
        matches!(
            self,
            Self::GetPermissions
                | Self::SetPermissions
                | Self::ListXattrs
                | Self::GetXattr
                | Self::SetXattr
                | Self::RemoveXattr
        )
    }

    /// Future operations conservatively count as mutations until explicitly classified.
    pub fn may_mutate(self) -> bool {
        !matches!(
            self,
            Self::Stat
                | Self::List
                | Self::Read
                | Self::ReadLink
                | Self::GetPermissions
                | Self::ListXattrs
                | Self::GetXattr
        )
    }
}
impl fmt::Display for Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Stat => "stat",
            Self::List => "list",
            Self::Read => "read",
            Self::ReadLink => "read link",
            Self::Write => "write",
            Self::CreateDirectory => "create directory",
            Self::Remove => "remove",
            Self::Rename => "rename",
            Self::GetPermissions => "get permissions",
            Self::SetPermissions => "set permissions",
            Self::ListXattrs => "list attributes",
            Self::GetXattr => "get attribute",
            Self::SetXattr => "set attribute",
            Self::RemoveXattr => "remove attribute",
        })
    }
}
/// Reasons a byte range cannot be represented.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum RangeError {
    /// The exclusive end would exceed the unsigned byte address space.
    #[error("exclusive range end exceeds the addressable byte range")]
    Overflow,
}
/// Byte offsets are never normalized. Zero length and reads beyond EOF yield
/// empty results; absent length means through EOF. Separate reads are not snapshots.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, CopyGetters)]
#[getset(get_copy = "pub")]
pub struct ReadRange {
    /// First byte to read.
    offset: u64,
    /// Maximum byte count, or through EOF when absent.
    length: Option<u64>,
}
impl ReadRange {
    /// Read from offset zero through EOF.
    pub const FULL: Self = Self {
        offset: 0,
        length: None,
    };
    /// Reject an overflowing exclusive end. A zero length is valid.
    pub fn new(offset: u64, length: Option<u64>) -> Result<Self, RangeError> {
        if let Some(length) = length {
            offset.checked_add(length).ok_or(RangeError::Overflow)?;
        }
        Ok(Self { offset, length })
    }
}
/// Remaining byte budget for a single read. EOF may occur before the range
/// is filled. Stream owners must retire a stream on a rejected chunk.
#[derive(Debug)]
pub struct ReadProgress {
    remaining: Option<u64>,
}
impl ReadProgress {
    /// Start tracking a newly opened range.
    pub fn new(range: ReadRange) -> Self {
        Self {
            remaining: range.length,
        }
    }

    /// Check and account for one non-EOF chunk, without advancing on error.
    pub fn accept(&mut self, bytes: &[u8]) -> Result<(), super::ContractViolation> {
        let invalid = super::ContractViolation::InvalidStream;
        if bytes.is_empty() {
            return Err(invalid);
        }
        if let Some(remaining) = &mut self.remaining {
            *remaining = remaining.checked_sub(bytes.len() as u64).ok_or(invalid)?;
        }
        Ok(())
    }
}

/// Inspect the entry at a canonical address.
#[derive(Clone, Debug, Eq, PartialEq, Getters)]
pub struct StatRequest {
    /// Canonical target address.
    #[getset(get = "pub")]
    path: StoragePath,
}

impl StatRequest {
    /// Logical operation used for admission and diagnostics.
    pub fn operation(&self) -> Operation {
        Operation::Stat
    }

    /// Transfer ownership of the validated path.
    pub fn into_path(self) -> StoragePath {
        self.path
    }

    /// Inspect the entry at this address, including the root.
    pub fn new(path: StoragePath) -> Self {
        Self { path }
    }
}

/// Read the final link's exact stored bytes as [`super::LinkTarget`], including
/// a dangling link. The result does not require UTF-8 or path validation.
#[derive(Clone, Debug, Eq, PartialEq, Getters)]
pub struct ReadLinkRequest {
    /// Canonical target address.
    #[getset(get = "pub")]
    path: StoragePath,
}

impl ReadLinkRequest {
    /// Logical operation used for admission and diagnostics.
    pub fn operation(&self) -> Operation {
        Operation::ReadLink
    }

    /// Transfer ownership of the validated path.
    pub fn into_path(self) -> StoragePath {
        self.path
    }

    /// Read the link itself at this address.
    pub fn new(path: StoragePath) -> Self {
        Self { path }
    }

    /// Require the observed entry to be a symbolic link.
    pub fn check_target(&self, kind: EntryType) -> Result<(), Rejection> {
        if kind == EntryType::Symlink {
            Ok(())
        } else {
            Err(Rejection::NotSymlink)
        }
    }
}

/// Read bytes from the regular file at the selected address.
#[derive(Clone, Debug, Eq, PartialEq, Getters, CopyGetters)]
pub struct ReadRequest {
    /// Canonical target address.
    #[getset(get = "pub")]
    path: StoragePath,
    /// Requested byte range.
    #[getset(get_copy = "pub")]
    range: ReadRange,
}

impl ReadRequest {
    /// Logical operation used for admission and diagnostics.
    pub fn operation(&self) -> Operation {
        Operation::Read
    }

    /// Transfer ownership of the path and range.
    pub fn into_parts(self) -> (StoragePath, ReadRange) {
        (self.path, self.range)
    }

    /// Bind the validated range to a canonical address.
    pub fn new(path: StoragePath, range: ReadRange) -> Self {
        Self { path, range }
    }

    /// Reject directories separately from other non-file entries.
    pub fn check_target(&self, kind: EntryType) -> Result<(), Rejection> {
        check_regular_file(kind)
    }
}

/// Destination existence policy applied at open and publication.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WriteMode {
    /// No destination entry may exist when the write is opened or published.
    CreateNew,
    /// Create an absent file or replace an existing regular file in full.
    /// Unlike [`crate::XattrWriteMode::Replace`], absence is allowed.
    CreateOrReplace,
}
impl WriteMode {
    /// Compatibility spelling for create-or-replace, including absent files.
    #[allow(non_upper_case_globals)]
    pub const Replace: Self = Self::CreateOrReplace;
}
/// Visibility required when a staged write commits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Publication {
    /// Stage until commit. A failed publication may leave visible partial effects.
    Staged,
    /// Commit makes the complete file visible atomically. A lost commit reply
    /// still leaves publication uncertain. This does not promise crash durability.
    Atomic,
}
/// Stage a complete file at a canonical name and publish on commit.
#[derive(Clone, Debug, Eq, PartialEq, Getters, CopyGetters)]
pub struct WriteRequest {
    /// Canonical target address.
    #[getset(get = "pub")]
    path: StoragePath,
    /// Required destination existence policy.
    #[getset(get_copy = "pub")]
    mode: WriteMode,
    /// Required visibility at commit.
    #[getset(get_copy = "pub")]
    publication: Publication,
}

impl WriteRequest {
    /// Logical operation used for admission and diagnostics.
    pub fn operation(&self) -> Operation {
        Operation::Write
    }

    /// Transfer ownership of the path, mode and publication guarantee.
    pub fn into_parts(self) -> (StoragePath, WriteMode, Publication) {
        (self.path, self.mode, self.publication)
    }

    /// Reject the root and retain both explicit write policies.
    pub fn new(
        path: StoragePath,
        mode: WriteMode,
        publication: Publication,
    ) -> Result<Self, RequestPathError> {
        require_non_root(&path)?;
        Ok(Self {
            path,
            mode,
            publication,
        })
    }

    /// Allow absence in either mode. An occupied create-new slot always fails first.
    pub fn check_target(&self, observed: Option<EntryType>) -> Result<(), Rejection> {
        match observed {
            None => Ok(()),
            Some(_) if self.mode == WriteMode::CreateNew => Err(Rejection::AlreadyExists),
            Some(kind) => check_regular_file(kind),
        }
    }
}

fn check_regular_file(kind: EntryType) -> Result<(), Rejection> {
    match kind {
        EntryType::File { .. } => Ok(()),
        EntryType::Directory => Err(Rejection::IsDirectory),
        EntryType::Symlink | EntryType::Other => Err(Rejection::NotRegularFile),
    }
}

/// Create one absent directory. Its parent must already exist.
#[derive(Clone, Debug, Eq, PartialEq, Getters)]
pub struct CreateDirectoryRequest {
    /// Canonical target address.
    #[getset(get = "pub")]
    path: StoragePath,
}

impl CreateDirectoryRequest {
    /// Logical operation used for admission and diagnostics.
    pub fn operation(&self) -> Operation {
        Operation::CreateDirectory
    }

    /// Transfer ownership of the validated path.
    pub fn into_path(self) -> StoragePath {
        self.path
    }

    /// Reject creation at the backend root.
    pub fn new(path: StoragePath) -> Result<Self, RequestPathError> {
        require_non_root(&path)?;
        Ok(Self { path })
    }

    /// Require the destination to be absent.
    pub fn check_target(&self, observed: Option<EntryType>) -> Result<(), Rejection> {
        match observed {
            None => Ok(()),
            Some(_) => Err(Rejection::AlreadyExists),
        }
    }
}

/// Canonical addresses that cannot form a request for the selected operation.
/// These checks run before dispatch and require no backend observations.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum RequestPathError {
    /// This mutation cannot target the root.
    #[error("the storage root cannot be modified by this request")]
    RootNotAllowed,
    /// Both addresses name the same slot.
    #[error("rename requires distinct source and destination addresses")]
    RenameSameAddress,
    /// The destination has the source as a strict component prefix.
    #[error("rename destination is beneath the source address")]
    RenameDestinationBelowSource,
}

fn require_non_root(path: &StoragePath) -> Result<(), RequestPathError> {
    if path.is_root() {
        Err(RequestPathError::RootNotAllowed)
    } else {
        Ok(())
    }
}

/// The kind of directory entry to remove. Both forms remove one entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemoveKind {
    /// A file, link itself, or other non-directory entry.
    NonDirectory,
    /// Remove one directory only if it has no children.
    EmptyDirectory,
}

/// Remove one selected entry. Removing a directory requires it to be empty.
#[derive(Clone, Debug, Eq, PartialEq, Getters, CopyGetters)]
pub struct RemoveRequest {
    /// Canonical target address.
    #[getset(get = "pub")]
    path: StoragePath,
    /// Required removal category.
    #[getset(get_copy = "pub")]
    kind: RemoveKind,
}

impl RemoveRequest {
    /// Logical operation used for admission and diagnostics.
    pub fn operation(&self) -> Operation {
        Operation::Remove
    }

    /// Transfer ownership of the path and removal category.
    pub fn into_parts(self) -> (StoragePath, RemoveKind) {
        (self.path, self.kind)
    }

    /// Reject removal of the backend root.
    pub fn new(path: StoragePath, kind: RemoveKind) -> Result<Self, RequestPathError> {
        require_non_root(&path)?;
        Ok(Self { path, kind })
    }

    /// Check category agreement. The executor separately checks directory emptiness.
    pub fn check_target(&self, kind: EntryType) -> Result<(), Rejection> {
        match (self.kind, kind == EntryType::Directory) {
            (RemoveKind::NonDirectory, true) => Err(Rejection::IsDirectory),
            (RemoveKind::EmptyDirectory, false) => Err(Rejection::NotDirectory),
            _ => Ok(()),
        }
    }
}

/// Destination existence policy for an atomic rename.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenameMode {
    /// Require an absent destination.
    NoReplace,
    /// Allow a compatible existing entry to be replaced.
    Replace,
}

/// The observation at a distinct rename destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenameDestination {
    /// No destination exists.
    Missing,
    /// A directory in this variant is empty.
    Occupied(EntryType),
    /// An occupied directory with at least one child.
    NonEmptyDirectory,
}

/// Atomically rename between two distinct canonical, non-root addresses.
/// A destination strictly below the source is invalid for either rename mode.
/// An equal-address rename is handled by the layer resolving the operands.
#[derive(Clone, Debug, Eq, PartialEq, Getters, CopyGetters)]
pub struct RenameRequest {
    /// Canonical address being moved.
    #[getset(get = "pub")]
    source: StoragePath,
    /// Canonical address to receive the entry.
    #[getset(get = "pub")]
    destination: StoragePath,
    /// Required destination existence policy.
    #[getset(get_copy = "pub")]
    mode: RenameMode,
}

impl RenameRequest {
    /// Logical operation used for admission and diagnostics.
    pub fn operation(&self) -> Operation {
        Operation::Rename
    }

    /// Transfer ownership of the source, destination and mode.
    pub fn into_parts(self) -> (StoragePath, StoragePath, RenameMode) {
        (self.source, self.destination, self.mode)
    }

    /// Validate the address pair before dispatch. Descendants are recognized
    /// at component boundaries using exact spelling.
    pub fn new(
        source: StoragePath,
        destination: StoragePath,
        mode: RenameMode,
    ) -> Result<Self, RequestPathError> {
        require_non_root(&source)?;
        require_non_root(&destination)?;
        if source == destination {
            return Err(RequestPathError::RenameSameAddress);
        }
        if destination
            .as_str()
            .strip_prefix(source.as_str())
            .is_some_and(|suffix| suffix.starts_with('/'))
        {
            return Err(RequestPathError::RenameDestinationBelowSource);
        }
        Ok(Self {
            source,
            destination,
            mode,
        })
    }

    /// Check existence policy before category compatibility and directory emptiness.
    pub fn decide_destination(
        &self,
        source: EntryType,
        destination: RenameDestination,
    ) -> Result<(), Rejection> {
        let kind = match destination {
            RenameDestination::Missing => return Ok(()),
            _ if self.mode == RenameMode::NoReplace => return Err(Rejection::AlreadyExists),
            RenameDestination::Occupied(kind) => kind,
            RenameDestination::NonEmptyDirectory => EntryType::Directory,
        };
        match (source == EntryType::Directory, kind == EntryType::Directory) {
            (true, false) => Err(Rejection::NotDirectory),
            (false, true) => Err(Rejection::IsDirectory),
            _ if destination == RenameDestination::NonEmptyDirectory => {
                Err(Rejection::DirectoryNotEmpty)
            }
            _ => Ok(()),
        }
    }
}
