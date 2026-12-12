//! Backend-independent storage contracts for Asset Hub.
//!
//! Browse [`address`], [`entry`], [`request`], [`directory`], [`attributes`],
//! [`capabilities`] and [`error`] by topic. [`adapter`] groups validation and
//! binding types. The root exports remain available to existing consumers.
//!
//! # Construction and boundaries
//! Requests use named constructors with explicit policies and borrowed accessors.
//! Constructors that validate addresses return `Result`. Executors can borrow
//! a request for synchronous work or for the lifetime of an async call.
//! [`AttributeRequest::into_parts`] transfers the path and action when a task
//! or protocol message needs to own them, including any attribute value buffer.
//! Optional capabilities default to unsupported and can be set on the value.
//! Addresses, names, permissions and page sizes have their own validation.
//!
//! Application ports can use these types in their interfaces, and adapters
//! implement those ports and enforce the execution contracts below. This crate
//! has no dependency on either layer. Native I/O, async execution, driver
//! identities, persistence and wire formats belong to those outer layers.
//! Optional attributes remain separate from basic metadata.
//!
//! Requests use canonical [`StoragePath`] addresses. The backend preserves
//! every symbolic link as an entry without following it, including in the
//! final slot. During canonical execution, any intermediate component found
//! to be a non-directory entry, including a symbolic link, is a namespace
//! mismatch. A namespace mismatch detected before effects returns
//! [`Rejection::Conflict`] with [`MutationOutcome::Unchanged`]. A retired
//! namespace generation or unusable resource binding returns
//! [`BackendFailure::Stale`]. Discard that binding and acquire a fresh one
//! before restarting. A missing path during a fresh lookup is
//! [`Rejection::NotFound`].
//! [`ReadRequest`] and replacement writes reject a link as
//! [`Rejection::NotRegularFile`]. [`StatRequest`], [`ReadLinkRequest`],
//! [`AttributeRequest`], non-directory removal and rename address the link
//! itself. An attribute operation that the backend cannot perform on the
//! link itself returns [`Rejection::Unsupported`] without effects.
//! Root is excluded from write, remove, rename and directory creation.
//! Directory creation requests create one directory under an existing parent.
//! [`RenameRequest::new`] rejects equal addresses and any destination strictly
//! below the source. The latter check compares complete address components
//! and requires no knowledge of the entry type.
//!
//! # Logical names and native storage
//! An [`EntryName`] or [`XattrName`] is identified by its original UTF-8 bytes.
//! `Report` and `report` are distinct, as are `é` and `e\u{301}`. The
//! namespace uses exact spelling for equality, hashing and ordering. A
//! [`StoragePath`] records validated names in order. Attribute keys occupy a
//! separate namespace.
//! Backslash and colon are excluded from entry names to keep addresses
//! portable across native path syntaxes, including Windows path separators,
//! drive prefixes and alternate data streams.
//!
//! Map each visible native name to its exact logical spelling. The adapter may
//! transcode a native character representation, such as UTF-16, only losslessly
//! and without changing the spelling. This contract defines no escaping,
//! case folding, replacement characters or Unicode normalization.
//!
//! A backend with exact native lookup can use it directly. A case-insensitive
//! or normalizing backend may participate if it can obtain the authoritative
//! spelling and bind that check to the entry or key used by the operation.
//! Check each name in the address and every attribute key. A native match for
//! `report` with actual spelling `Report` is absent for exact lookup.
//! Operations that require the exact entry or key return [`Rejection::NotFound`]
//! or [`Rejection::AttributeNotFound`], respectively. If the operation would
//! create the absent spelling, the occupied native slot instead fails as
//! [`Rejection::EquivalentNameOccupied`]. This applies to a rename to a
//! differently spelled equivalent name in the same directory, even if the
//! equivalent slot is its own source. This is a persistent rejection while
//! the equivalent name occupies the slot. Retrying a rename to an equivalent
//! spelling of the source does not remove that limitation.
//! Creation and replacement must enforce these checks atomically
//! with the name binding, including concurrent or staged mutations. An adapter
//! that cannot enforce exact lookup or safe mutation rejects the affected
//! operation as [`Rejection::Unsupported`].
//!
//! A valid logical name outside the backend's usable repertoire fails as
//! [`Rejection::UnsupportedName`], for example a reserved device name or a
//! spelling the backend would rewrite on creation. A native component or key
//! that exceeds the backend's length limit fails as [`Rejection::NameTooLong`],
//! measured in native units. Check the logical address bound before native
//! length limits. A 256-byte component can fit the logical address and still
//! fail on a backend with a 255-byte component limit. Joining individually
//! valid components into an address beyond [`MAX_PATH_BYTES`] fails as
//! [`Rejection::PathTooLong`]. A separate backend-wide address restriction
//! that cannot be satisfied by component-wise addressing is [`Rejection::Unsupported`].
//!
//! Enumeration and direct access use the same visible namespace and spelling.
//! Entries outside the exported namespace must also be outside direct lookup.
//! If a visible native entry or attribute key cannot be represented, fail the
//! page or attribute listing with [`BackendFailure::UnrepresentableName`].
//! A single visible name with a forbidden character or invalid UTF-8 can
//! therefore fail a listing request. If a visible spelling decodes but is
//! unsupported for direct access, fail with the same rejection as lookup.
//! When an individually representable child would make its full address too
//! long, fail with
//! [`Rejection::PathTooLong`]. Sort and paginate by logical spelling. Under
//! unchanged namespace and access conditions, a listed child's address
//! identifies the same slot for direct access.
//!
//! Malformed caller input fails with its value validation error. A malformed
//! logical name in a protocol claim, or an adapter returning an alias as an
//! exact match, is a contract violation. Classify by the affected response
//! as [`ContractViolation::InvalidEntry`], [`ContractViolation::InvalidPage`]
//! or [`ContractViolation::InvalidAttributes`]. These cases differ from
//! decoding an authoritative native name via [`EntryName::from_backend_bytes`]
//! or [`XattrName::from_backend_bytes`]. Logical value and page validation
//! cannot prove native spelling, atomicity or agreement with direct lookup.
//!
//! # Failure model
//! Value errors describe construction failures without guessing input provenance.
//! Validation-to-validation From conversions preserve structural nesting only.
//! Adapters explicitly classify request/response errors and retain their causes.
//! [`RequestPathError`] rejects canonical addresses that violate an operation's
//! constructor rules. Every `RequestPathError` converts to
//! [`Failure::InvalidRequest`], including a rename into the source subtree.
//! `InvalidRequest` reports input that cannot form a valid dispatchable
//! operation. [`Failure::InvalidBinding`] reports a valid request that
//! disagrees with its binding. [`ContractViolation`]
//! describes defects at the adapter boundary.
//! [`StorageError`] records the reason and the effects of the whole attempt
//! independently. [`MutationOutcome::Unchanged`] requires evidence that no
//! covered change occurred or can still occur. [`MutationOutcome::Unknown`]
//! includes known partial changes and effects that cannot be ruled out.
//! Reconcile either case before replaying an unprotected mutation.
//! The adapter keeps diagnostics in the private error source. Public Display
//! and Debug expose only the operation, reason and outcome.
//!
//! | Failure scenario | Example reason | Outcome |
//! | --- | --- | --- |
//! | Operation rejected locally before dispatch | `Rejected(Unsupported)` | `Unchanged` |
//! | Backend confirms the attempt was rejected without effects | `Rejected(Conflict)` | `Unchanged` |
//! | Write staging failed and publication was never enabled | `Backend(CapacityExceeded)` | `Unchanged` |
//! | Commit failed and the backend confirms it never applied and cannot apply later | `Backend(TimedOut)` | `Unchanged` |
//! | Commit timed out or the reply was lost and publication is unresolved | `Backend(TimedOut)` or `Backend(Unavailable)` | `Unknown` |
//! | Non-atomic publication exposed a prefix before failing | `Backend(CapacityExceeded)` | `Unknown` |
//! | Partial visibility breached an atomic publication guarantee | `Contract(CapabilityMismatch)` | `Unknown` |
//! | Recursive creation left one or more visible parents before failing | `Rejected(NotDirectory)` | `Unknown` |
//! | Abort or private cleanup failed and publication is ruled out | `Backend(Unavailable)` | `Unchanged` |
//! | A read-only operation failed, with or without an incidental access-time update | `Backend(TimedOut)` | `Unchanged` |
//!
//! Choose the reason from the actual failure and use evidence of effects to
//! choose [`StorageError::without_effects`] or [`StorageError::after_dispatch`].
//! A backend guarantee must cover the correlated attempt and its earlier steps.
//! An unchanged target observed later does not establish that a delayed commit
//! cannot still publish or that no transient change was visible. A rollback
//! can justify `Unchanged` when no covered change ever became visible and the
//! attempt is fenced from applying later.
//!
//! A staged write has one logical operation identity across staging, commit,
//! abort and cleanup. The port retains the phase and any correlation needed
//! to establish effects. Private cleanup after a commit failure retains the
//! original reason and outcome. Additional cleanup diagnostics may be
//! retained in the private source. Abort and commit close the writer to
//! further calls even on failure. A dispatched commit may still complete.
//! A read-only operation that changes covered state violates the execution
//! contract. Incidental access times and automatic bookkeeping are outside
//! the scope of the outcome.
//!
//! An `Unchanged` failure leaves the retry decision to the caller's policy.
//! Check the reason, deadline, cancellation intent and current preconditions,
//! then open a fresh writer with replayable data for a retried write. For
//! `Unknown`, reconcile against the original backend generation, the
//! destination identity or expected absence, and any affected parent
//! directories before replay. A higher layer may instead supply an
//! authoritative operation receipt or an explicit deduplication guarantee.
//! The domain error carries none of those bindings or replay inputs. A
//! read-only failure may have delivered part of a stream. The caller supplies
//! the consumed offset and any identity or version needed to resume it.
//!
//! ```
//! use ah_vfs_storage::{
//!     BackendFailure, Failure, MutationOutcome, Operation, StorageError,
//! };
//! let error = StorageError::after_dispatch(
//!     Operation::Write,
//!     Failure::Backend(BackendFailure::TimedOut),
//!     Some(Box::new(std::io::Error::other("private backend diagnostic"))),
//! );
//! assert_eq!(error.outcome(), MutationOutcome::Unknown);
//! assert!(!error.to_string().contains("private backend diagnostic"));
//! ```
//!
//! # Capability declarations
//! Writes carry nonempty modes; directory guarantees carry a directory model;
//! writable attributes include reading. These combinations are valid by construction.
//! Each capability update returns a valid declaration.
//! [`MutationBinding`] declares whether final-slot checks are atomic with
//! mutation. An observed mismatch before effects is `Conflict` with
//! `Unchanged`. No-replace rename, create-new publication and single-directory
//! creation check destination absence atomically at either guarantee level.
//!
//! Use [`Capabilities::supports`] to discover whether a backend offers an
//! operation. Use [`Capabilities::require_write`] to check the mode and
//! publication guarantee required by a particular write request.
//!
//! ```
//! use ah_vfs_storage::{
//!     Capabilities, Operation, Publication, Rejection, StoragePath, WriteMode,
//!     WriteModes, WriteRequest, WriteSupport,
//! };
//! let capabilities = Capabilities::default()
//!     .with_write(WriteSupport::staged(WriteModes::CreateNew, false));
//! assert!(capabilities.supports(Operation::Write));
//!
//! let path = StoragePath::parse("documents/report.txt")?;
//! let staged = WriteRequest::new(path.clone(), WriteMode::CreateNew, Publication::Staged)?;
//! capabilities.require_write(&staged)?;
//!
//! let atomic = WriteRequest::new(path, WriteMode::CreateNew, Publication::Atomic)?;
//! assert_eq!(capabilities.require_write(&atomic), Err(Rejection::Unsupported));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ```compile_fail
//! #![deny(unused_must_use)]
//! use ah_vfs_storage::Capabilities;
//! let capabilities = Capabilities::default();
//! capabilities.with_list(true);
//! ```
//!
//! # Validated values
//! ```
//! use ah_vfs_storage::{PageSize, ReadRange};
//! let range = ReadRange::new(u64::MAX, Some(1));
//! assert!(range.is_err());
//! assert_eq!(PageSize::new(20)?.get(), 20);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Directory pagination
//! Before enumerating, the executor supplies a [`DirectorySelection`]
//! established independently of the page payload. The decoder correlates the
//! response with the request and checks the page's reported address and
//! identity against the selection, even on empty pages. If the executor
//! cannot supply an independent selection, the operation is
//! [`Rejection::Unsupported`].
//!
//! Producers emit entries in strictly increasing UTF-8 byte order by name,
//! strictly after the cursor. On backends that enumerate in an unspecified
//! order, such as local filesystems, each page can require a full scan and
//! sorting or ordered selection to determine the next entries. Each [`Entry`]
//! retains its canonical address so it can be used independently of the page,
//! which repeats the directory prefix for each listed child.
//!
//! A continuation carries the selected address, identity and exclusive name.
//! Resume only at the same address and incarnation in the same backend
//! generation. A selection can expire within that generation. Start a new
//! listing if resuming returns [`BackendFailure::Stale`].
//! [`ListRequest::bind_selection`] reports value mismatches as
//! [`ListBindingError`]. Classify caller-supplied mismatches as
//! [`Failure::InvalidBinding`] and incorrect adapter selections as
//! [`ContractViolation::InvalidPage`].
//! This protects directory identity, while the contents are live. Changes
//! before the cursor may be missed and renames can move entries across it.
//! The cursor is a continuation value, rather than a stored snapshot or a
//! grant of access. The executor checks authorization on each page.
//! Producers must explicitly report whether there are more entries. Decoders
//! must explicitly supply a next name or an end marker. A full page can be
//! either final or followed by more data.
//!
//! ```
//! use ah_vfs_storage::{DirectoryIdentity, DirectoryPage, DirectorySelection,
//!     Entry, EntryType, ListRequest, PageSize, StoragePath};
//! let query = ListRequest::new(StoragePath::parse("actual")?, PageSize::DEFAULT);
//! // The executor independently obtained the directory identity.
//! let identity = DirectoryIdentity::from_bytes([1; 16]);
//! let selected = DirectorySelection::from_lookup(StoragePath::parse("actual")?, identity);
//! let bound = query.bind_selection(selected)?;
//! let entry = Entry::new(StoragePath::parse("actual/a")?, EntryType::Directory, None)?;
//! let page = DirectoryPage::new(&bound, vec![entry], true)?;
//! let (reported, entries, next) = page.into_parts();
//! let decoded = DirectoryPage::from_parts(
//!     &bound, reported.address(), reported.identity(), entries, next,
//! )?;
//! let cursor = decoded.continuation().ok_or("continuation")?;
//! assert_eq!(cursor.after().as_str(), "a");
//! let continuation = ListRequest::continuing(cursor, query.size());
//! assert!(continuation.after().is_some());
//! let resumed = continuation.bind_selection(bound.selection().clone())?;
//! assert_eq!(resumed.after().map(|name| name.as_str()), Some("a"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Omitting the producer's completion decision is a compile error.
//! ```compile_fail
//! use ah_vfs_storage::{BoundListRequest, DirectoryPage};
//! fn finish(bound: &BoundListRequest) {
//!     DirectoryPage::new(bound, vec![]);
//! }
//! ```
//!
//! Omitting the decoder's end marker is a compile error, even for an empty page.
//! ```compile_fail
//! use ah_vfs_storage::{BoundListRequest, DirectoryPage};
//! fn finish(bound: &BoundListRequest) {
//!     DirectoryPage::from_parts(bound, bound.selection().address(), bound.selection().identity(), vec![]);
//! }
//! ```
//!
//! A response needs a binding independently obtained for the request.
//! ```compile_fail
//! use ah_vfs_storage::{DirectoryIdentity, DirectoryPage, ListRequest, StoragePath};
//! fn decode(request: &ListRequest, reported: &StoragePath, identity: DirectoryIdentity) {
//!     DirectoryPage::from_parts(request, reported, identity, vec![], None);
//! }
//! ```
//!
//! # Response validation
//! Validate each successful result against independently selected input.
//! [`EntryExpectation`] checks the canonical address and guaranteed category,
//! [`DirectoryPage::validate_against`] checks pagination, [`ReadProgress`]
//! tracks the byte budget and [`AttributeExpectation`] checks typed results.
//! Adapters own wire tags, encoding limits and protocol negotiation. They
//! must preserve absent values, exact names and the original failure outcome.
//!
//! # Public extension boundaries
//! Operation modes, their fixed support sets and mutation outcomes are closed.
//! An added case changes what an executor must handle and breaks exhaustive matches.
//!
//! `Operation`, failure and validation categories, `EntryType`, `WriteSupport`,
//! `DirectorySupport`, `AttributeAction`, `AttributeResult` and
//! `AttributeExpectation` are open. Callers matching those enums provide
//! a fallback. Construct extensible payloads through named functions and
//! match them with `..`. Attribute actions with a fixed permission value or
//! removal name use direct tuple variants, and their payload shapes are fixed.
//! New optional fields on extensible payloads can use defaults in existing
//! constructors. Changing a constructor signature, a fixed payload or the
//! semantics of an existing case remains a breaking change.
//!
//! ```compile_fail
//! use ah_vfs_storage::EntryType;
//! let file = EntryType::File { size: None };
//! ```
//!
//! ```compile_fail
//! use ah_vfs_storage::{WriteModes, WriteSupport};
//! let writes = WriteSupport::Staged { modes: WriteModes::Both, atomic_publish: false };
//! ```
//!
//! ```compile_fail
//! use ah_vfs_storage::DirectorySupport;
//! let directories = DirectorySupport::Hierarchical { create: false, persistent_empty: false };
//! ```
//!
//! ```compile_fail
//! use ah_vfs_storage::DirectorySupport;
//! let directories = DirectorySupport::Prefix { create: false, persistent_empty: false };
//! ```
//!
//! ```compile_fail
//! use ah_vfs_storage::AttributeAction;
//! use std::num::NonZeroUsize;
//! let action = AttributeAction::ListXattrs { max_bytes: NonZeroUsize::MIN };
//! ```
//!
//! ```compile_fail
//! use ah_vfs_storage::{AttributeAction, XattrName};
//! use std::num::NonZeroUsize;
//! fn get(name: XattrName) -> AttributeAction {
//!     AttributeAction::GetXattr { name, max_bytes: NonZeroUsize::MIN }
//! }
//! ```
//!
//! ```compile_fail
//! use ah_vfs_storage::{AttributeAction, XattrName, XattrWriteMode};
//! fn set(name: XattrName, value: Vec<u8>) -> AttributeAction {
//!     AttributeAction::SetXattr { name, value, mode: XattrWriteMode::Upsert }
//! }
//! ```
//!
//! Known extensible payloads require `..` in external patterns.
//! ```compile_fail
//! use ah_vfs_storage::AttributeAction;
//! fn count(action: AttributeAction) -> Option<usize> {
//!     match action { AttributeAction::ListXattrs { max_bytes } => Some(max_bytes.get()), _ => None }
//! }
//! ```
//!
//! ```compile_fail
//! use ah_vfs_storage::EntryType;
//! fn size(kind: EntryType) -> Option<u64> {
//!     match kind { EntryType::File { size } => size, _ => None }
//! }
//! ```
//!
//! An open enum still requires a fallback after matching all known cases.
//! ```compile_fail
//! use ah_vfs_storage::AttributeAction;
//! fn check(action: AttributeAction) {
//!     match action {
//!         AttributeAction::GetPermissions | AttributeAction::SetPermissions(_)
//!         | AttributeAction::ListXattrs { .. } | AttributeAction::GetXattr { .. }
//!         | AttributeAction::SetXattr { .. } | AttributeAction::RemoveXattr(_) => {}
//!     }
//! }
//! ```
//!
//! Attribute responses can gain new result types.
//! ```compile_fail
//! use ah_vfs_storage::AttributeResult;
//! fn check(result: AttributeResult) {
//!     match result {
//!         AttributeResult::Permissions(_) | AttributeResult::Names(_)
//!         | AttributeResult::Value(_) | AttributeResult::Unit => (),
//!     }
//! }
//! ```
//!
//! A write request requires an explicit publication guarantee.
//! ```compile_fail
//! use ah_vfs_storage::{StoragePath, WriteMode, WriteRequest};
//! fn write(path: StoragePath) {
//!     WriteRequest::new(path, WriteMode::CreateNew);
//! }
//! ```
//!
//! A directory cannot carry a file length.
//! ```compile_fail
//! use ah_vfs_storage::EntryType;
//! let directory = EntryType::Directory { size: Some(10) };
//! ```
//!
//! Write requests reject the root address.
//! ```
//! use ah_vfs_storage::{Publication, RequestPathError, StoragePath, WriteMode, WriteRequest};
//! assert_eq!(
//!     WriteRequest::new(StoragePath::root(), WriteMode::CreateNew, Publication::Atomic),
//!     Err(RequestPathError::RootNotAllowed),
//! );
//! ```
//!
//! Private fields prevent bypassing validation.
//! ```compile_fail
//! use ah_vfs_storage::ReadRange;
//! let range = ReadRange { offset: u64::MAX, length: Some(1) };
//! ```
//!
//! Fallible constructors return a result that must be handled.
//! ```compile_fail
//! use ah_vfs_storage::ReadRange;
//! ReadRange::new(0, None).offset();
//! ```
//!
//! A value error has no implicit operational classification.
//! ```compile_fail
//! use ah_vfs_storage::{PathError, StorageError};
//! let error: StorageError = PathError::Absolute.into();
//! ```
//!
//! An operational error computes its outcome from the chosen constructor.
//! ```compile_fail
//! use ah_vfs_storage::{Failure, MutationOutcome, Operation, Rejection, StorageError};
//! let error = StorageError::after_dispatch(Operation::Write, Failure::Rejected(Rejection::Conflict), None);
//! let changed = StorageError { outcome: MutationOutcome::Unchanged, ..error };
//! ```

pub mod address;
pub mod attributes;
pub mod capabilities;
pub mod directory;
pub mod entry;
pub mod error;
mod failure;
mod link_target;
pub mod request;

/// Response checks and binding values used by drivers, executors and codecs.
/// A well-formed value does not authenticate a handle, authorize access or
/// establish the lifetime of a backend generation.
pub mod adapter {
    pub use super::{
        AttributeExpectation, BoundListRequest, DirectoryIdentity, DirectorySelection,
        EntryExpectation, ReadProgress, RenameDestination,
    };
}

pub use address::{EntryName, MAX_PATH_BYTES, NameError, PathError, StoragePath};
pub use attributes::{
    AttributeAction, AttributeExpectation, AttributeRequest, AttributeResult, Permissions,
    PermissionsError, XattrList, XattrListError, XattrName, XattrNameError, XattrWriteMode,
};
pub use capabilities::{
    AttributeSupport, Capabilities, DirectorySupport, MutationBinding, ReadSupport, RenameSupport,
    WriteModes, WriteSupport,
};
pub use directory::{
    BoundListRequest, DirectoryCursor, DirectoryIdentity, DirectoryPage, DirectoryPageError,
    DirectorySelection, ListBindingError, ListRequest, PageSize, PageSizeError,
};
pub use entry::{Entry, EntryError, EntryExpectation, EntryType};
pub use error::StorageError;
pub use failure::{BackendFailure, ContractViolation, Failure, MutationOutcome, Rejection};
pub use link_target::LinkTarget;
pub use request::{
    CreateDirectoryRequest, Operation, Publication, RangeError, ReadLinkRequest, ReadProgress,
    ReadRange, ReadRequest, RemoveKind, RemoveRequest, RenameDestination, RenameMode,
    RenameRequest, RequestPathError, StatRequest, WriteMode, WriteRequest,
};
