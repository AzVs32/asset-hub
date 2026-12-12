//! Exact portable attribute values; no request/response error classification.
use super::{BackendFailure, ContractViolation, Operation, StoragePath};
use getset::Getters;
use std::num::NonZeroUsize;
use thiserror::Error;

/// Reasons a native mode cannot be represented as portable permissions.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum PermissionsError {
    /// The value includes bits outside the portable mask.
    #[error("permission bits exceed the portable mode mask")]
    InvalidBits,
}
/// rwx and special mode bits (0o7777), independent of entry type, ownership and ACLs.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Permissions(u16);
impl Permissions {
    /// Reject bits outside 0o7777, including native entry-type bits.
    pub fn new(bits: u32) -> Result<Self, PermissionsError> {
        if bits & !0o7777 != 0 {
            return Err(PermissionsError::InvalidBits);
        }
        Ok(Self(bits as u16))
    }
    /// Return all permission and special bits as a mode mask.
    pub fn bits(self) -> u32 {
        u32::from(self.0)
    }
}
/// Reasons an extended attribute key is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum XattrNameError {
    /// The key has no bytes.
    #[error("attribute name is empty")]
    Empty,
    /// The key exceeds [`XattrName::MAX_BYTES`].
    #[error("attribute name exceeds the UTF-8 byte limit")]
    TooLong,
    /// A NUL would terminate the key prematurely.
    #[error("attribute name contains NUL")]
    Nul,
}
/// A nonempty UTF-8 key of at most 255 bytes, without NUL. Equality, hashing
/// and ordering use the original UTF-8 bytes. Path separators and dot components
/// have no special meaning in a key. The adapter checks native restrictions.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct XattrName(String);
impl XattrName {
    /// Maximum length of one UTF-8 key, excluding any terminator.
    pub const MAX_BYTES: usize = 255;
    /// Validate a nonempty, NUL-free key within the byte limit.
    pub fn parse(value: &str) -> Result<Self, XattrNameError> {
        Self::validate(value)?;
        Ok(Self(value.into()))
    }

    fn validate(value: &str) -> Result<(), XattrNameError> {
        if value.is_empty() {
            return Err(XattrNameError::Empty);
        }
        if value.len() > Self::MAX_BYTES {
            return Err(XattrNameError::TooLong);
        }
        if value.contains('\0') {
            return Err(XattrNameError::Nul);
        }
        Ok(())
    }
    /// Decode an authoritative backend attribute key supplied as UTF-8 bytes.
    /// Invalid UTF-8 or an invalid logical key is
    /// [`BackendFailure::UnrepresentableName`]. For a logical input or a
    /// protocol claim, use [`Self::parse`] and classify at that boundary.
    pub fn from_backend_bytes(value: &[u8]) -> Result<Self, BackendFailure> {
        let text = std::str::from_utf8(value).map_err(|_| BackendFailure::UnrepresentableName)?;
        Self::parse(text).map_err(|_| BackendFailure::UnrepresentableName)
    }
    /// Borrow the exact key text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl std::fmt::Display for XattrName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl std::str::FromStr for XattrName {
    type Err = XattrNameError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}
impl TryFrom<String> for XattrName {
    type Error = XattrNameError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::validate(&value)?;
        Ok(Self(value))
    }
}
/// Existence policy enforced atomically, never with a separate lookup then write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum XattrWriteMode {
    /// Set a key whether present or absent.
    Upsert,
    /// Require an absent key.
    CreateNew,
    /// Require an existing key.
    Replace,
}

/// A permissions or extended-attribute operation on one entry. Use the named
/// constructors for actions with extensible options and `..` when matching
/// those fields. The permission value and removal name are fixed payloads.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum AttributeAction {
    /// Read the selected entry's mode.
    GetPermissions,
    /// Replace all portable mode bits.
    SetPermissions(Permissions),
    /// List all keys in byte order.
    #[non_exhaustive]
    ListXattrs {
        /// Total byte budget including one NUL per key.
        max_bytes: NonZeroUsize,
    },
    /// Fetch a single binary value.
    #[non_exhaustive]
    GetXattr {
        /// The exact key to read.
        name: XattrName,
        /// Maximum value length in bytes.
        max_bytes: NonZeroUsize,
    },
    /// Store one complete value atomically under the requested existence condition.
    #[non_exhaustive]
    SetXattr {
        /// The exact key to set.
        name: XattrName,
        /// The binary payload, which may be empty.
        value: Vec<u8>,
        /// Required key existence at the moment of the write.
        mode: XattrWriteMode,
    },
    /// Delete an existing key.
    RemoveXattr(XattrName),
}

impl AttributeAction {
    /// Request a complete name list within the encoded byte budget.
    pub fn list_xattrs(max_bytes: NonZeroUsize) -> Self {
        Self::ListXattrs { max_bytes }
    }

    /// Request the complete value or a limit error.
    pub fn get_xattr(name: XattrName, max_bytes: NonZeroUsize) -> Self {
        Self::GetXattr { name, max_bytes }
    }

    /// Set an owned binary value with an explicit existence policy.
    pub fn set_xattr(name: XattrName, value: Vec<u8>, mode: XattrWriteMode) -> Self {
        Self::SetXattr { name, value, mode }
    }
    /// Identify the operation for capability checks and failure classification.
    pub fn operation(&self) -> Operation {
        match self {
            AttributeAction::GetPermissions => Operation::GetPermissions,
            AttributeAction::SetPermissions(_) => Operation::SetPermissions,
            AttributeAction::ListXattrs { .. } => Operation::ListXattrs,
            AttributeAction::GetXattr { .. } => Operation::GetXattr,
            AttributeAction::SetXattr { .. } => Operation::SetXattr,
            AttributeAction::RemoveXattr(_) => Operation::RemoveXattr,
        }
    }

    /// The expected result alternative and the request's bound on its contents.
    pub fn expectation(&self) -> AttributeExpectation {
        match self {
            Self::GetPermissions => AttributeExpectation::Permissions,
            Self::ListXattrs { max_bytes, .. } => AttributeExpectation::Names(*max_bytes),
            Self::GetXattr { max_bytes, .. } => AttributeExpectation::Value(*max_bytes),
            Self::SetPermissions(_) | Self::SetXattr { .. } | Self::RemoveXattr(_) => {
                AttributeExpectation::Unit
            }
        }
    }
}

/// An attribute request addresses the final directory entry itself.
///
/// On a symbolic link, an action the backend cannot apply to the link itself
/// fails with [`crate::Rejection::Unsupported`] without effects. The backend
/// never applies the action to the link target.
///
/// The address is canonical. Use [`Self::into_parts`] when
/// a protocol message or queued operation needs to own the address and action.
#[derive(Clone, Debug, Eq, PartialEq, Getters)]
pub struct AttributeRequest {
    /// Address of the entry itself.
    #[getset(get = "pub")]
    path: StoragePath,
    /// Attribute operation and its parameters.
    #[getset(get = "pub")]
    action: AttributeAction,
}

impl AttributeRequest {
    /// Bind the action to a canonical address without following the final link.
    pub fn new(path: StoragePath, action: AttributeAction) -> Self {
        Self { path, action }
    }

    /// Move out the validated path and action, including any attribute value
    /// buffer, without cloning them.
    pub fn into_parts(self) -> (StoragePath, AttributeAction) {
        (self.path, self.action)
    }

    /// Identify the operation selected by the action.
    pub fn operation(&self) -> Operation {
        self.action.operation()
    }
}

/// A completed attribute operation. Empty binary data and an empty list are valid.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum AttributeResult {
    /// The portable mode returned by a permissions read.
    Permissions(Permissions),
    /// A complete, ordered name list.
    Names(XattrList),
    /// The complete binary value of one key.
    Value(Vec<u8>),
    /// A successful mutation without a payload.
    Unit,
}

/// The result shape and byte budget derived from an attribute request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum AttributeExpectation {
    /// Expect a portable mode.
    Permissions,
    /// Expect a complete name list within the given encoded length.
    Names(NonZeroUsize),
    /// Expect a binary value within the given byte limit.
    Value(NonZeroUsize),
    /// Expect successful completion without data.
    Unit,
}

impl AttributeExpectation {
    /// Reject mismatched result variants and oversized lists or values.
    pub fn validate(self, result: &AttributeResult) -> Result<(), ContractViolation> {
        let valid = match (self, result) {
            (Self::Permissions, AttributeResult::Permissions(_))
            | (Self::Unit, AttributeResult::Unit) => true,
            (Self::Names(limit), AttributeResult::Names(names)) => {
                names.encoded_len() <= limit.get()
            }
            (Self::Value(limit), AttributeResult::Value(value)) => value.len() <= limit.get(),
            _ => false,
        };
        if valid {
            Ok(())
        } else {
            Err(ContractViolation::InvalidAttributes)
        }
    }
}

/// Reasons a complete attribute name list cannot be returned.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum XattrListError {
    /// Names are duplicated or out of order.
    #[error("attribute names must be strictly increasing")]
    NotOrdered,
    /// The encoded list exceeds the caller's limit.
    #[error("attribute name list exceeds the requested byte limit")]
    TooLarge,
}
/// A complete sorted name list. The encoded size includes a NUL per name;
/// results exceeding the caller's bound fail instead of being truncated.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XattrList(Vec<XattrName>);
impl XattrList {
    /// Check strict byte order and total length including one terminator per name.
    pub fn new(names: Vec<XattrName>, max_bytes: NonZeroUsize) -> Result<Self, XattrListError> {
        if names.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(XattrListError::NotOrdered);
        }
        let mut size = 0usize;
        for name in &names {
            size = size
                .checked_add(name.as_str().len() + 1)
                .ok_or(XattrListError::TooLarge)?;
            if size > max_bytes.get() {
                return Err(XattrListError::TooLarge);
            }
        }
        Ok(Self(names))
    }
    /// Byte length including all NUL terminators.
    pub fn encoded_len(&self) -> usize {
        self.0.iter().map(|name| name.as_str().len() + 1).sum()
    }
    /// Borrow the strictly increasing names.
    pub fn names(&self) -> &[XattrName] {
        &self.0
    }
    /// Move out the validated names in order.
    pub fn into_names(self) -> Vec<XattrName> {
        self.0
    }
}

impl AsRef<str> for XattrName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}
impl std::borrow::Borrow<str> for XattrName {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}
impl From<XattrName> for String {
    fn from(value: XattrName) -> Self {
        value.0
    }
}
