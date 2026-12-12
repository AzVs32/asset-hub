//! Live, bounded directory enumeration with validated requests and responses.
use super::{Entry, EntryName, EntryType, Operation, Rejection, StoragePath};
use getset::{CopyGetters, Getters};
use thiserror::Error;

/// Reasons a directory page limit is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum PageSizeError {
    /// A page must permit at least one entry.
    #[error("page size must be positive")]
    Zero,
    /// The limit exceeds [`PageSize::MAX`].
    #[error("page size exceeds the maximum")]
    TooLarge,
}
/// A positive upper bound on the number of entries in one page.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PageSize(usize);
impl PageSize {
    /// Largest page accepted by the storage contract.
    pub const MAX: usize = 1000;
    /// Default page size when the caller has no preference.
    pub const DEFAULT: Self = Self(100);
    /// Require a count in the inclusive range from one to [`Self::MAX`].
    pub fn new(value: usize) -> Result<Self, PageSizeError> {
        if value == 0 {
            return Err(PageSizeError::Zero);
        }
        if value > Self::MAX {
            return Err(PageSizeError::TooLarge);
        }
        Ok(Self(value))
    }
    /// Return the validated entry count.
    pub fn get(self) -> usize {
        self.0
    }
}
impl Default for PageSize {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A backend-supplied directory incarnation identity. Within an execution
/// boundary, equality must identify the same directory in the same backend
/// generation. A replaced directory or a different backend generation must
/// have a different identity, even at the same address.
/// Hashing is suitable for maps within that execution boundary.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct DirectoryIdentity([u8; 16]);

impl DirectoryIdentity {
    /// Import a 128-bit token. The issuer must prevent reuse across live
    /// instances and replacements. These bytes alone convey no authority.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// Borrow the opaque bytes for lossless transport.
    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

/// The address and identity of a directory selected by the executor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectorySelection {
    address: StoragePath,
    identity: DirectoryIdentity,
}

impl DirectorySelection {
    /// Move out the address and identity without cloning.
    pub fn into_parts(self) -> (StoragePath, DirectoryIdentity) {
        (self.address, self.identity)
    }

    /// Supply an actual directory binding established by the executor, such as
    /// through lookup or a retained handle. The caller attests to the origin.
    /// Values copied from a page payload do not establish this binding.
    pub fn from_lookup(address: StoragePath, identity: DirectoryIdentity) -> Self {
        Self { address, identity }
    }

    /// Canonical address at selection time.
    pub fn address(&self) -> &StoragePath {
        &self.address
    }

    /// Directory incarnation supplied by the executor.
    pub fn identity(&self) -> DirectoryIdentity {
        self.identity
    }
}

/// A position in a live directory listing, identified by the selected
/// directory and an exclusive name. It is usable while the backend can
/// verify the selection in the same generation. An expired selection
/// returns [`crate::BackendFailure::Stale`] when the cursor is used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryCursor {
    selection: DirectorySelection,
    after: EntryName,
}

impl DirectoryCursor {
    /// Move out the selection and after without cloning.
    pub fn into_parts(self) -> (DirectorySelection, EntryName) {
        (self.selection, self.after)
    }

    /// Construct a continuation from a directory selection and an exclusive
    /// name. This checks the combined address length. The executor must
    /// independently verify the live selection before enumerating a page.
    pub fn from_checkpoint(
        selection: DirectorySelection,
        after: EntryName,
    ) -> Result<Self, super::PathError> {
        selection.address().join(&after)?;
        Ok(Self { selection, after })
    }

    /// Directory and generation to resume.
    pub fn selection(&self) -> &DirectorySelection {
        &self.selection
    }

    /// Last consumed name, excluded from the next page.
    pub fn after(&self) -> &EntryName {
        &self.after
    }
}

/// Enumerate a canonical directory with an optional live continuation.
#[derive(Clone, Debug, Eq, PartialEq, Getters, CopyGetters)]
pub struct ListRequest {
    /// Canonical address to enumerate.
    #[getset(get = "pub")]
    directory: StoragePath,
    after: Option<DirectoryCursor>,
    /// Maximum number of entries to return.
    #[getset(get_copy = "pub")]
    size: PageSize,
}

impl ListRequest {
    /// Logical operation used for admission and diagnostics.
    pub fn operation(&self) -> Operation {
        Operation::List
    }

    /// Transfer ownership of the directory, optional cursor and page limit.
    pub fn into_parts(self) -> (StoragePath, Option<DirectoryCursor>, PageSize) {
        (self.directory, self.after, self.size)
    }

    /// Reject a non-directory before opening a page.
    pub fn check_target(&self, kind: EntryType) -> Result<(), Rejection> {
        if kind.is_directory() {
            Ok(())
        } else {
            Err(Rejection::NotDirectory)
        }
    }

    /// Start at the first name of the selected directory.
    pub fn new(directory: StoragePath, size: PageSize) -> Self {
        Self {
            directory,
            after: None,
            size,
        }
    }

    /// Resume after the checkpoint with a possibly different page limit.
    pub fn continuing(cursor: DirectoryCursor, size: PageSize) -> Self {
        Self {
            directory: cursor.selection.address.clone(),
            after: Some(cursor),
            size,
        }
    }

    /// Borrow the exclusive checkpoint, if this is a continuation.
    pub fn after(&self) -> Option<&DirectoryCursor> {
        self.after.as_ref()
    }

    /// Bind the independently established selection for this enumeration.
    /// This checks address and identity agreement. The executor verifies the
    /// lifetime of the selection separately.
    pub fn bind_selection(
        &self,
        selection: DirectorySelection,
    ) -> Result<BoundListRequest, ListBindingError> {
        self.clone().into_bound(selection)
    }

    /// Bind an owned request without cloning its address or cursor. This checks
    /// value agreement only. The executor still owns live handle validation.
    pub fn into_bound(
        self,
        selection: DirectorySelection,
    ) -> Result<BoundListRequest, ListBindingError> {
        if self.directory() != selection.address() {
            return Err(ListBindingError::AddressMismatch);
        }
        if self
            .after()
            .is_some_and(|cursor| cursor.selection != selection)
        {
            return Err(ListBindingError::CursorSelectionMismatch);
        }
        Ok(BoundListRequest {
            request: self,
            selection,
        })
    }
}

/// The request and supplied selection disagree as values.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum ListBindingError {
    /// The selected address differs from the requested address.
    #[error("selection address differs from the requested directory")]
    AddressMismatch,
    /// The checkpoint refers to a different directory incarnation.
    #[error("selection differs from the cursor's directory selection")]
    CursorSelectionMismatch,
}

/// A canonical listing request with the independently established selection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundListRequest {
    request: ListRequest,
    selection: DirectorySelection,
}

impl BoundListRequest {
    /// Move out the request and selection without cloning.
    pub fn into_parts(self) -> (ListRequest, DirectorySelection) {
        (self.request, self.selection)
    }

    /// Borrow the original listing parameters.
    pub fn request(&self) -> &ListRequest {
        &self.request
    }

    /// Borrow the selection established outside the response.
    pub fn selection(&self) -> &DirectorySelection {
        &self.selection
    }

    /// Maximum number of entries accepted in the response.
    pub fn size(&self) -> PageSize {
        self.request.size
    }

    /// Exclusive lower bound on the first child name.
    pub fn after(&self) -> Option<&EntryName> {
        self.request.after().map(DirectoryCursor::after)
    }
}

/// Reasons a directory page fails structural or request validation.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum DirectoryPageError {
    /// The response identifies a different address or incarnation.
    #[error("page directory disagrees with the bound directory")]
    UnexpectedDirectory,
    /// The response exceeds the requested page size.
    #[error("page exceeds the requested entry count")]
    TooManyEntries,
    /// An entry is outside the directory or is not a direct child.
    #[error("page contains an entry outside the bound directory")]
    NotAChild,
    /// Names are duplicated or out of byte order.
    #[error("page entries must be strictly increasing")]
    NotOrdered,
    /// The first name does not advance past the cursor.
    #[error("page contains an entry at or before the exclusive cursor")]
    BeforeCursor,
    /// An empty page cannot advance the cursor.
    #[error("an empty page cannot provide a continuation")]
    EmptyContinuation,
    /// The supplied continuation differs from the final name.
    #[error("continuation does not match the final returned entry")]
    MismatchedCursor,
}

/// A page checked against a bound request. Each continuation derives its name
/// from the final returned entry and retains the selected directory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryPage {
    selection: DirectorySelection,
    entries: Vec<Entry>,
    next: Option<EntryName>,
}

impl DirectoryPage {
    /// Build a page from entries read through the bound directory. Producers
    /// use the same exact name mapping as lookup and explicitly decide whether
    /// more entries remain. This checks logical page structure. The producer
    /// establishes the native spelling of each entry.
    pub fn new(
        bound: &BoundListRequest,
        entries: Vec<Entry>,
        has_more: bool,
    ) -> Result<Self, DirectoryPageError> {
        check_page_size(bound.size(), entries.len())?;
        let after = bound.after();
        let mut previous = None;
        for entry in &entries {
            let (parent, name) = entry
                .path()
                .split_name()
                .ok_or(DirectoryPageError::NotAChild)?;
            if parent != bound.selection.address.as_str() {
                return Err(DirectoryPageError::NotAChild);
            }
            check_after_cursor(after, name)?;
            if previous.is_some_and(|previous| name <= previous) {
                return Err(DirectoryPageError::NotOrdered);
            }
            previous = Some(name);
        }
        let next = if has_more {
            Some(
                entries
                    .last()
                    .and_then(|entry| entry.path().name())
                    .ok_or(DirectoryPageError::EmptyContinuation)?,
            )
        } else {
            None
        };
        Ok(Self {
            selection: bound.selection.clone(),
            entries,
            next,
        })
    }

    /// Decode a page against the binding already established for this request.
    /// Check both response claims, even for an empty page. The binding must
    /// originate outside the page payload. Decoders explicitly supply the
    /// response's next name or its end marker.
    pub fn from_parts(
        bound: &BoundListRequest,
        reported_address: &StoragePath,
        reported_identity: DirectoryIdentity,
        entries: Vec<Entry>,
        next: Option<EntryName>,
    ) -> Result<Self, DirectoryPageError> {
        if reported_address != bound.selection.address()
            || reported_identity != bound.selection.identity()
        {
            return Err(DirectoryPageError::UnexpectedDirectory);
        }
        let page = Self::new(bound, entries, next.is_some())?;
        if page.next != next {
            return Err(DirectoryPageError::MismatchedCursor);
        }
        Ok(page)
    }

    /// Recheck this page against the current request, borrowing its entries.
    ///
    /// Construction has already checked child paths, order and continuation.
    /// This checks directory identity and address, the current size limit and
    /// the exclusive cursor. An ordered page only needs its first name checked.
    /// The executor remains responsible for verifying the live directory binding.
    pub fn validate_against(&self, bound: &BoundListRequest) -> Result<(), DirectoryPageError> {
        if self.selection() != bound.selection() {
            return Err(DirectoryPageError::UnexpectedDirectory);
        }
        check_page_size(bound.size(), self.entries.len())?;
        if let Some((_, name)) = self
            .entries
            .first()
            .and_then(|entry| entry.path().split_name())
        {
            check_after_cursor(bound.after(), name)?;
        }
        Ok(())
    }

    /// Borrow the directory binding checked at construction.
    pub fn selection(&self) -> &DirectorySelection {
        &self.selection
    }

    /// Borrow the ordered direct children.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Build a cursor at the final name when more entries remain.
    pub fn continuation(&self) -> Option<DirectoryCursor> {
        let after = self.next.as_ref()?.clone();
        Some(DirectoryCursor {
            selection: self.selection.clone(),
            after,
        })
    }

    /// Take a checkpoint at an already validated entry, for example when a
    /// namespace composition consumes only a prefix of this page.
    pub fn checkpoint(&self, index: usize) -> Option<DirectoryCursor> {
        Some(DirectoryCursor {
            selection: self.selection.clone(),
            after: self.entries.get(index)?.path().name()?,
        })
    }

    /// The validated fields for encoding a page response.
    pub fn into_parts(self) -> (DirectorySelection, Vec<Entry>, Option<EntryName>) {
        (self.selection, self.entries, self.next)
    }
}

fn check_page_size(size: PageSize, len: usize) -> Result<(), DirectoryPageError> {
    if len > size.get() {
        return Err(DirectoryPageError::TooManyEntries);
    }
    Ok(())
}

fn check_after_cursor(after: Option<&EntryName>, name: &str) -> Result<(), DirectoryPageError> {
    if after.is_some_and(|after| name <= after.as_str()) {
        return Err(DirectoryPageError::BeforeCursor);
    }
    Ok(())
}
