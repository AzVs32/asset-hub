use derive_more::{AsRef, Display, Into};
use std::collections::HashSet;
use std::str::FromStr;
use std::sync::Arc;
use thiserror::Error;

/// Maximum length of a [`StorageKind`] in bytes, including the colon.
pub const MAX_STORAGE_KIND_BYTES: usize = 64;
const STORAGE_KIND_SEPARATOR: char = ':';
const STORAGE_CORE_NAMESPACE: &str = "core";

/// A case-sensitive `namespace:name` identifier of at most [`MAX_STORAGE_KIND_BYTES`] bytes.
///
/// Both parts must be nonempty and may contain ASCII letters, digits, `.`, `-`,
/// and `_`. Both `try_from` and `str::parse` validate the spelling. Use
/// [`StorageKindRegistry::contains`] to check whether the kind is registered.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, AsRef, Display, Into)]
pub struct StorageKind(#[as_ref(str)] Arc<str>);

impl StorageKind {
    /// Returns `core:file`, the built-in kind for regular files.
    pub fn file() -> Self {
        Self::core("file")
    }

    /// Returns `core:directory`, the built-in kind for directories.
    pub fn directory() -> Self {
        Self::core("directory")
    }

    /// Returns `core:symlink`, the built-in kind for symbolic links.
    pub fn symlink() -> Self {
        Self::core("symlink")
    }

    /// Borrows the namespace before the colon, preserving its original spelling.
    pub fn namespace(&self) -> &str {
        self.parts().0
    }

    /// Borrows the name after the colon, including any dots.
    pub fn name(&self) -> &str {
        self.parts().1
    }

    /// Borrows the complete identifier with its original spelling.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn core(name: &str) -> Self {
        Self(format!("{STORAGE_CORE_NAMESPACE}{STORAGE_KIND_SEPARATOR}{name}").into())
    }

    fn parts(&self) -> (&str, &str) {
        self.as_str()
            .split_once(STORAGE_KIND_SEPARATOR)
            .unwrap_or((self.as_str(), ""))
    }
}

impl TryFrom<&str> for StorageKind {
    type Error = StorageKindError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        validate_storage_kind(value)?;
        Ok(Self(value.into()))
    }
}

impl FromStr for StorageKind {
    type Err = StorageKindError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::try_from(value)
    }
}

/// A read-only set of independent storage kinds.
///
/// Every registry includes [`StorageKind::file()`], [`StorageKind::directory()`],
/// and [`StorageKind::symlink()`]. Drivers can declare additional kinds when
/// building the registry. Kinds have no parent or child relationships.
#[derive(Debug)]
pub struct StorageKindRegistry {
    kinds: HashSet<StorageKind>,
}

impl StorageKindRegistry {
    /// Starts a builder with no driver declarations.
    pub fn builder() -> StorageKindRegistryBuilder {
        StorageKindRegistryBuilder::default()
    }

    /// Returns whether this exact identifier is registered.
    pub fn contains(&self, kind: &StorageKind) -> bool {
        self.kinds.contains(kind)
    }

    /// Borrows each built-in and driver-declared kind once in unspecified order.
    /// The iterator's `len()` reports the number of kinds remaining.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &StorageKind> {
        self.kinds.iter()
    }
}

/// Iterates over the same kinds as [`StorageKindRegistry::iter`] by reference.
impl<'a> IntoIterator for &'a StorageKindRegistry {
    type Item = &'a StorageKind;
    type IntoIter = std::collections::hash_set::Iter<'a, StorageKind>;

    fn into_iter(self) -> Self::IntoIter {
        self.kinds.iter()
    }
}

/// Collects driver declarations for a [`StorageKindRegistry`].
#[derive(Debug, Default)]
pub struct StorageKindRegistryBuilder {
    kinds: Vec<StorageKind>,
}

impl StorageKindRegistryBuilder {
    /// Records a custom kind. [`Self::build`] checks all declarations together.
    pub fn register(&mut self, kind: StorageKind) {
        self.kinds.push(kind);
    }

    /// Combines driver declarations with the built-in kinds.
    ///
    /// # Errors
    ///
    /// Returns [`StorageKindRegistryError::ReservedNamespace`] for a declaration
    /// in the `core` namespace or [`StorageKindRegistryError::Duplicate`] for
    /// repeated declarations of the same custom kind.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfs_storage::{StorageKind, StorageKindRegistry};
    ///
    /// let socket = StorageKind::try_from("linux:socket")?;
    /// let mut builder = StorageKindRegistry::builder();
    /// builder.register(socket.clone());
    /// let registry = builder.build()?;
    ///
    /// assert!(registry.contains(&StorageKind::file()));
    /// assert!(registry.contains(&socket));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn build(self) -> Result<StorageKindRegistry, StorageKindRegistryError> {
        let mut kinds = HashSet::from([
            StorageKind::file(),
            StorageKind::directory(),
            StorageKind::symlink(),
        ]);

        for kind in self.kinds {
            if kind.namespace() == STORAGE_CORE_NAMESPACE {
                return Err(StorageKindRegistryError::ReservedNamespace(kind));
            }
            if !kinds.insert(kind.clone()) {
                return Err(StorageKindRegistryError::Duplicate(kind));
            }
        }
        Ok(StorageKindRegistry { kinds })
    }
}

/// Reasons why a string cannot be parsed as a [`StorageKind`].
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum StorageKindError {
    /// The identifier is empty.
    #[error("storage-kind cannot be empty")]
    Empty,
    /// The identifier exceeds [`MAX_STORAGE_KIND_BYTES`] bytes.
    #[error("storage-kind exceeds {MAX_STORAGE_KIND_BYTES} bytes")]
    TooLong,
    /// The colon separating the namespace and name is missing.
    #[error("storage-kind must have the form namespace{STORAGE_KIND_SEPARATOR}name")]
    InvalidFormat,
    /// The namespace is empty or contains a disallowed character.
    #[error("invalid storage-kind namespace")]
    InvalidNamespace,
    /// The name is empty or contains a disallowed character, including a second colon.
    #[error("invalid storage-kind name")]
    InvalidName,
}

/// Errors produced when building a [`StorageKindRegistry`].
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum StorageKindRegistryError {
    /// The same custom kind was declared more than once.
    #[error("duplicate storage-kind: {0}")]
    Duplicate(StorageKind),
    /// A driver declared a kind in the reserved `core` namespace.
    #[error("reserved namespace: {0}")]
    ReservedNamespace(StorageKind),
}

fn validate_storage_kind(value: &str) -> Result<(), StorageKindError> {
    if value.is_empty() {
        return Err(StorageKindError::Empty);
    }
    if value.len() > MAX_STORAGE_KIND_BYTES {
        return Err(StorageKindError::TooLong);
    }

    let (namespace, name) = value
        .split_once(STORAGE_KIND_SEPARATOR)
        .ok_or(StorageKindError::InvalidFormat)?;

    if !valid_storage_kind_segment(namespace) {
        return Err(StorageKindError::InvalidNamespace);
    }
    if !valid_storage_kind_segment(name) {
        return Err(StorageKindError::InvalidName);
    }

    Ok(())
}

fn valid_storage_kind_segment(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}
