//! Infallible capability composition: contradictory declarations have no representation.
use super::{
    Operation, Publication, ReadRange, ReadRequest, Rejection, RenameMode, RenameRequest,
    WriteMode, WriteRequest,
};
use getset::CopyGetters;

/// Available byte-range read semantics.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ReadSupport {
    /// No file reads.
    #[default]
    None,
    /// Offset-zero reads, including bounded prefixes. Arbitrary offsets require Range.
    Sequential,
    /// Arbitrary offsets with optional length bounds.
    Range,
}
impl ReadSupport {
    /// Whether the offset and length can be honored.
    pub fn supports(self, range: ReadRange) -> bool {
        match self {
            Self::None => false,
            Self::Sequential => range.offset() == 0,
            Self::Range => true,
        }
    }
}
/// A nonempty set of write modes. There is no empty mode set to contradict
/// an atomic-publication promise; absence of writing is WriteSupport::None.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WriteModes {
    /// Only absent destinations may be written.
    CreateNew,
    /// Only create-or-replace requests are supported.
    CreateOrReplace,
    /// Both existence policies are supported.
    Both,
}
impl WriteModes {
    /// Compatibility spelling for create-or-replace, including absent files.
    #[allow(non_upper_case_globals)]
    pub const Replace: Self = Self::CreateOrReplace;

    /// Whether the requested existence policy is available.
    pub fn supports(self, mode: WriteMode) -> bool {
        // Enumerate both axes: adding a mode or declaration must force a review.
        match (self, mode) {
            (Self::CreateNew | Self::Both, WriteMode::CreateNew)
            | (Self::CreateOrReplace | Self::Both, WriteMode::CreateOrReplace) => true,
            (Self::CreateNew, WriteMode::CreateOrReplace)
            | (Self::CreateOrReplace, WriteMode::CreateNew) => false,
        }
    }
}
/// Supported complete-file writes and their publication guarantees.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum WriteSupport {
    /// No file writes.
    #[default]
    None,
    /// All writes stage until commit. Atomic visibility never implies crash durability.
    #[non_exhaustive]
    Staged {
        /// Supported existence policies.
        modes: WriteModes,
        /// Whether every listed mode can publish atomically.
        atomic_publish: bool,
    },
    /// Both modes are staged, but only the named mode can publish atomically.
    #[non_exhaustive]
    Mixed {
        /// The only mode with atomic publication.
        atomic: WriteMode,
    },
}
impl WriteSupport {
    /// Declare staged writes with an explicit, nonempty set of supported modes.
    pub fn staged(modes: WriteModes, atomic_publish: bool) -> Self {
        Self::Staged {
            modes,
            atomic_publish,
        }
    }
    /// Declare the strongest publication for each mode. `None` disables that mode.
    /// Uniform declarations retain the same representation as [`Self::staged`].
    pub fn per_mode(
        create_new: Option<Publication>,
        create_or_replace: Option<Publication>,
    ) -> Self {
        use Publication::{Atomic, Staged};
        match (create_new, create_or_replace) {
            (None, None) => Self::None,
            (Some(p), None) => Self::staged(WriteModes::CreateNew, p == Atomic),
            (None, Some(p)) => Self::staged(WriteModes::CreateOrReplace, p == Atomic),
            (Some(Atomic), Some(Staged)) => Self::Mixed {
                atomic: WriteMode::CreateNew,
            },
            (Some(Staged), Some(Atomic)) => Self::Mixed {
                atomic: WriteMode::CreateOrReplace,
            },
            (Some(Atomic), Some(Atomic)) => Self::staged(WriteModes::Both, true),
            (Some(Staged), Some(Staged)) => Self::staged(WriteModes::Both, false),
        }
    }

    /// Atomic publication also satisfies a staged request for the same mode.
    pub fn supports(self, mode: WriteMode, publication: Publication) -> bool {
        // A new guarantee cannot inherit atomic support merely by being non-Staged.
        let requires_atomic = match publication {
            Publication::Staged => false,
            Publication::Atomic => true,
        };
        match self {
            Self::None => false,
            Self::Mixed { atomic } => !requires_atomic || mode == atomic,
            Self::Staged {
                modes,
                atomic_publish,
            } => modes.supports(mode) && (!requires_atomic || atomic_publish),
        }
    }
}
/// Directory representation and persistence guarantees.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum DirectorySupport {
    /// No directory model declared.
    #[default]
    None,
    /// Directories are explicit nodes in a hierarchy.
    #[non_exhaustive]
    Hierarchical {
        /// Whether a single absent directory can be created.
        create: bool,
        /// Whether an empty directory survives removal of its last child.
        persistent_empty: bool,
    },
    /// Markers and file/prefix collisions are adapter-specific and must be documented.
    #[non_exhaustive]
    Prefix {
        /// Whether a prefix can be created explicitly.
        create: bool,
        /// Whether an empty prefix remains observable.
        persistent_empty: bool,
    },
}
impl DirectorySupport {
    /// Declare a hierarchy with explicit creation and empty-directory guarantees.
    pub fn hierarchical(create: bool, persistent_empty: bool) -> Self {
        Self::Hierarchical {
            create,
            persistent_empty,
        }
    }
    /// Declare prefix directories without assuming marker or empty-directory support.
    pub fn prefix(create: bool, persistent_empty: bool) -> Self {
        Self::Prefix {
            create,
            persistent_empty,
        }
    }
    /// Whether single-directory creation is declared.
    pub fn can_create(self) -> bool {
        match self {
            Self::None => false,
            Self::Hierarchical { create, .. } | Self::Prefix { create, .. } => create,
        }
    }
    /// Whether directories remain visible without children.
    pub fn persistent_empty(self) -> bool {
        match self {
            Self::None => false,
            Self::Hierarchical {
                persistent_empty, ..
            }
            | Self::Prefix {
                persistent_empty, ..
            } => persistent_empty,
        }
    }
}
/// All supported renames are atomic within one backend namespace, never copy/delete.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RenameSupport {
    /// No atomic rename.
    #[default]
    None,
    /// Only renames requiring absence.
    NoReplace,
    /// Only renames allowing replacement.
    Replace,
    /// Both destination policies.
    Both,
}
impl RenameSupport {
    /// Whether the destination policy is available.
    pub fn supports(self, mode: RenameMode) -> bool {
        match (self, mode) {
            (Self::NoReplace | Self::Both, RenameMode::NoReplace)
            | (Self::Replace | Self::Both, RenameMode::Replace) => true,
            (Self::None, RenameMode::NoReplace | RenameMode::Replace)
            | (Self::NoReplace, RenameMode::Replace)
            | (Self::Replace, RenameMode::NoReplace) => false,
        }
    }
}
/// Attribute writing always includes reading. Availability and authorization
/// are checked per call and can depend on the selected entry type.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AttributeSupport {
    /// No access to this attribute family.
    #[default]
    None,
    /// Read access only.
    Read,
    /// Read and mutation access.
    ReadWrite,
}
impl AttributeSupport {
    /// Whether reading this family is declared.
    pub fn can_read(self) -> bool {
        match self {
            Self::None => false,
            Self::Read | Self::ReadWrite => true,
        }
    }
    /// Whether mutation of this family is declared.
    pub fn can_write(self) -> bool {
        match self {
            Self::None | Self::Read => false,
            Self::ReadWrite => true,
        }
    }
}

/// The guarantee against replacement of the final name before a mutation.
/// Consumers that need conditional mutation can require the stronger level.
/// The declared guarantee applies regardless of whether a caller reads it.
///
/// No-replace rename, create-new publication and single-directory creation
/// check destination absence atomically under either level. An exact name
/// can yield [`Rejection::AlreadyExists`], or [`Rejection::Conflict`] if the
/// slot changed after observation. A differently spelled equivalent occupant
/// yields [`Rejection::EquivalentNameOccupied`]. These rejections leave
/// effects unchanged.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum MutationBinding {
    /// The parent and generation are enforced through the effect. The final
    /// slot is checked before dispatch. A mismatch at that check is a conflict
    /// with unchanged effects. A later replacement can occupy the name when
    /// the effect runs, including a different entry type during rename.
    #[default]
    ParentPinned,
    /// The final slot is checked atomically with the effect. A mismatch is
    /// rejected as [`Rejection::Conflict`] before any effect occurs.
    FinalSlotAtomic,
}

/// Driver-wide operation and guarantee declarations, shared by all opened backends.
/// Composition is infallible because each supported mode carries its prerequisites.
/// The default declaration supports no operations. Each `with_*` method
/// returns the declaration with one capability updated. Backend/path/authorization
/// restrictions remain operation failures, and declarations do not prove
/// implementation correctness.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, CopyGetters)]
#[getset(get_copy = "pub")]
pub struct Capabilities {
    /// Whether entry metadata can be queried.
    stat: bool,
    /// Whether directories can be enumerated.
    list: bool,
    /// Whether single entries can be removed.
    remove: bool,
    /// Supported file ranges.
    read: ReadSupport,
    /// Reading a symbolic link returns its stored target bytes.
    read_link: bool,
    /// Supported publication policies by write mode.
    write: WriteSupport,
    /// Directory representation and persistence.
    directories: DirectorySupport,
    /// Supported atomic rename policies.
    rename: RenameSupport,
    /// Portable mode access.
    permissions: AttributeSupport,
    /// Extended attribute access.
    xattrs: AttributeSupport,
    /// Final-slot verification guarantee.
    mutation_binding: MutationBinding,
}
impl Capabilities {
    /// Set metadata lookup support.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_stat(mut self, stat: bool) -> Self {
        self.stat = stat;
        self
    }

    /// Set bounded directory enumeration support.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_list(mut self, list: bool) -> Self {
        self.list = list;
        self
    }

    /// Set removal support for non-directories and empty directories.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_remove(mut self, remove: bool) -> Self {
        self.remove = remove;
        self
    }

    /// Set the range policy for regular files.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_read(mut self, read: ReadSupport) -> Self {
        self.read = read;
        self
    }

    /// Set access to stored symbolic-link bytes.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_read_link(mut self, read_link: bool) -> Self {
        self.read_link = read_link;
        self
    }

    /// Set supported existence policies and publication guarantees.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_write(mut self, write: WriteSupport) -> Self {
        self.write = write;
        self
    }

    /// Set directory model, creation and persistence.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_directories(mut self, directories: DirectorySupport) -> Self {
        self.directories = directories;
        self
    }

    /// Set supported atomic rename modes.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_rename(mut self, rename: RenameSupport) -> Self {
        self.rename = rename;
        self
    }

    /// Set access to portable permissions.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_permissions(mut self, permissions: AttributeSupport) -> Self {
        self.permissions = permissions;
        self
    }

    /// Set access to extended attributes.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_xattrs(mut self, xattrs: AttributeSupport) -> Self {
        self.xattrs = xattrs;
        self
    }

    /// Set the final-slot guarantee shared by mutations.
    #[must_use = "capability updates return a new declaration"]
    pub fn with_mutation_binding(mut self, mutation_binding: MutationBinding) -> Self {
        self.mutation_binding = mutation_binding;
        self
    }

    /// Coarse operation admission; read/write/rename requests must additionally
    /// check their requested modes and guarantees with the require_* methods.
    pub fn supports(self, operation: Operation) -> bool {
        match operation {
            Operation::Stat => self.stat,
            Operation::List => self.list,
            Operation::Remove => self.remove,
            Operation::Read => match self.read {
                ReadSupport::None => false,
                ReadSupport::Sequential | ReadSupport::Range => true,
            },
            Operation::ReadLink => self.read_link,
            Operation::Write => match self.write {
                WriteSupport::None => false,
                WriteSupport::Staged { .. } | WriteSupport::Mixed { .. } => true,
            },
            Operation::CreateDirectory => self.directories.can_create(),
            Operation::Rename => match self.rename {
                RenameSupport::None => false,
                RenameSupport::NoReplace | RenameSupport::Replace | RenameSupport::Both => true,
            },
            Operation::GetPermissions => self.permissions.can_read(),
            Operation::SetPermissions => self.permissions.can_write(),
            Operation::ListXattrs | Operation::GetXattr => self.xattrs.can_read(),
            Operation::SetXattr | Operation::RemoveXattr => self.xattrs.can_write(),
        }
    }
    /// Reject an unavailable operation. Use the request-specific checks below
    /// for ranges, publication guarantees and rename modes.
    pub fn require(self, operation: Operation) -> Result<(), Rejection> {
        require(self.supports(operation))
    }

    /// The attribute interface and its declared access levels, if present.
    pub fn attributes(self) -> Option<(AttributeSupport, AttributeSupport)> {
        match (self.permissions, self.xattrs) {
            (AttributeSupport::None, AttributeSupport::None) => None,
            support => Some(support),
        }
    }

    /// Reject an unsupported read offset before opening the file.
    pub fn require_read(self, request: &ReadRequest) -> Result<(), Rejection> {
        self.require_read_range(request.range())
    }
    /// Require both the requested existence policy and publication guarantee.
    pub fn require_write(self, request: &WriteRequest) -> Result<(), Rejection> {
        self.require_write_mode(request.mode(), request.publication())
    }
    /// Require atomic rename with the requested destination policy.
    pub fn require_rename(self, request: &RenameRequest) -> Result<(), Rejection> {
        self.require_rename_mode(request.mode())
    }
    /// Check the range before resolving an address.
    pub fn require_read_range(self, range: ReadRange) -> Result<(), Rejection> {
        require(self.read.supports(range))
    }

    /// Check both write policies before resolving an address.
    pub fn require_write_mode(
        self,
        mode: WriteMode,
        publication: Publication,
    ) -> Result<(), Rejection> {
        require(self.write.supports(mode, publication))
    }

    /// Check the destination policy before resolving either address.
    pub fn require_rename_mode(self, mode: RenameMode) -> Result<(), Rejection> {
        require(self.rename.supports(mode))
    }
}
fn require(supported: bool) -> Result<(), Rejection> {
    if supported {
        Ok(())
    } else {
        Err(Rejection::Unsupported)
    }
}
