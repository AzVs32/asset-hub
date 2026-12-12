//! Public failure semantics, independent of diagnostics and transport status codes.
use thiserror::Error;

/// A supported request could not be satisfied under its preconditions.
/// These reasons alone never establish whether a dispatched mutation had effects.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum Rejection {
    /// No entry exists at the requested exact address.
    #[error("entry was not found")]
    NotFound,
    /// The requested slot is already occupied.
    #[error("destination already exists")]
    AlreadyExists,
    /// The caller lacks access to the selected resource.
    #[error("access is denied")]
    AccessDenied,
    /// A directory was required.
    #[error("entry is not a directory")]
    NotDirectory,
    /// The selected directory cannot be used as a non-directory.
    #[error("entry is a directory")]
    IsDirectory,
    /// The operation requires a regular file.
    #[error("entry is not a regular file")]
    NotRegularFile,
    /// The selected entry has no symbolic-link target.
    #[error("entry is not a symbolic link")]
    NotSymlink,
    /// One logical entry component or attribute key exceeds the backend's
    /// native length limit, measured in the backend's own units.
    #[error("name exceeds the backend component or key length limit")]
    NameTooLong,
    /// The backend cannot address or store this valid logical spelling
    /// exactly, for example because it reserves the name or rewrites it.
    #[error("exact name is unsupported by the backend")]
    UnsupportedName,
    /// The exact name is absent, but a differently spelled name occupies the
    /// same native slot and prevents creation.
    #[error("a differently spelled name occupies the native slot")]
    EquivalentNameOccupied,
    /// The logical address exceeds its UTF-8 byte bound.
    #[error("path exceeds the logical address limit")]
    PathTooLong,
    /// Only an empty directory can be replaced or removed.
    #[error("directory is not empty")]
    DirectoryNotEmpty,
    /// The operation or requested guarantee is unavailable.
    #[error("requested operation or guarantee is unsupported")]
    Unsupported,
    /// The live namespace no longer agrees with the observations for this attempt.
    #[error("namespace changed after observation")]
    Conflict,
    /// The requested atomic operation spans devices.
    #[error("operation crosses a device boundary")]
    CrossDevice,
    /// The selected entry lacks the named attribute.
    #[error("attribute was not found")]
    AttributeNotFound,
    /// A caller-specified limit would be exceeded.
    #[error("requested size limit would be exceeded")]
    LimitExceeded,
}

/// Failures of data, backend availability or the current resource lifetime.
/// Persisted backend records and driver configuration have their own application errors.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum BackendFailure {
    /// The backend cannot currently serve the request.
    #[error("backend is unavailable")]
    Unavailable,
    /// The operation exceeded its deadline.
    #[error("operation deadline expired")]
    TimedOut,
    /// The attempt was cancelled.
    #[error("operation was cancelled")]
    Cancelled,
    /// The backend is throttling requests.
    #[error("backend throttled the operation")]
    RateLimited,
    /// The backend ran out of storage or quota.
    #[error("backend capacity or quota was exhausted")]
    CapacityExceeded,
    /// Stored contents or metadata are corrupt.
    #[error("stored entry data is corrupt")]
    CorruptData,
    /// An authoritative native directory entry name or attribute key is outside
    /// the logical namespace and cannot be returned as a logical name.
    #[error("backend name cannot be represented losslessly")]
    UnrepresentableName,
    /// The requested session has already terminated.
    #[error("resource is closed")]
    Closed,
    /// A binding has expired or is outside the current resource scope, or its
    /// generation has retired. Discard it and acquire a fresh binding before
    /// restarting.
    #[error("resource binding is stale")]
    Stale,
    /// A backend failure outside the specific categories.
    #[error("backend operation failed")]
    Other,
}

/// Bugs at an adapter boundary, separate from invalid caller input or stored data.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum ContractViolation {
    /// The declared capability combination is inconsistent.
    #[error("adapter declaration is malformed")]
    InvalidDeclaration,
    /// The reply envelope or result alternative is unexpected.
    #[error("adapter response is malformed or unexpected")]
    InvalidResponse,
    /// Entry metadata violates the selected address or category.
    #[error("adapter returned invalid entry metadata")]
    InvalidEntry,
    /// The listing violates its page, cursor or selection constraints.
    #[error("adapter returned an invalid directory page")]
    InvalidPage,
    /// An attribute response violates its shape or size limit.
    #[error("adapter returned invalid attributes")]
    InvalidAttributes,
    /// Chunk contents, EOF or total byte count violate the read contract.
    #[error("adapter violated the byte-stream contract")]
    InvalidStream,
    /// The adapter failed to uphold a declared capability, such as atomic
    /// visibility during a write publication.
    #[error("adapter interfaces disagree with its declaration")]
    CapabilityMismatch,
}

/// Why an operation failed. No variant contains backend text or caller data.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum Failure {
    /// The input cannot form a valid operation at the dispatch boundary.
    /// A typed validation or preparation error can be retained as the source.
    /// Canonical request constructors report [`crate::RequestPathError`] directly.
    #[error("request is invalid")]
    InvalidRequest,
    /// A valid request disagrees with the backend observation supplied by the caller.
    #[error("request does not match its backend binding")]
    InvalidBinding,
    /// A request precondition or policy prevented completion.
    #[error("{0}")]
    Rejected(Rejection),
    /// A backend or resource failure interrupted the attempt.
    #[error("{0}")]
    Backend(BackendFailure),
    /// An adapter violated the storage contract.
    #[error("{0}")]
    Contract(ContractViolation),
}

impl From<crate::RequestPathError> for Failure {
    fn from(_: crate::RequestPathError) -> Self {
        Self::InvalidRequest
    }
}

/// The failed attempt's effects on visible directory entries, published
/// contents and explicitly managed attributes, including permissions and
/// extended attributes. Incidental access times and other automatic
/// bookkeeping, private staging and cleanup of private resources are outside
/// this scope. Effects on visible parents count as well as effects on the
/// final target.
///
/// This is independent of the cause and carries no retry authorization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MutationOutcome {
    /// The entire attempt is confirmed to have made no covered changes and
    /// cannot make any later. A visible change followed by cleanup does not
    /// qualify.
    Unchanged,
    /// Covered effects are possible or known to have occurred. This includes
    /// confirmed partial changes and publication followed by a failure to
    /// complete the operation. Reconcile before any unprotected replay.
    Unknown,
}
impl std::fmt::Display for MutationOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unchanged => "no mutation effects",
            Self::Unknown => "mutation effects require reconciliation",
        })
    }
}
