use derive_more::{AsRef, Display, Into};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::Arc;
use thiserror::Error;

/// Maximum length of an [`EntryType`] in bytes, including the colon.
pub const MAX_ENTRY_TYPE_BYTES: usize = 64;
const ENTRY_TYPE_SEPARATOR: char = ':';
const CORE_NAMESPACE: &str = "core";

/// A case-sensitive `namespace:name` identifier of at most [`MAX_ENTRY_TYPE_BYTES`] bytes.
///
/// Both parts must be nonempty and may contain ASCII letters, digits, `.`, `-`,
/// and `_`. Both `try_from` and `str::parse` check the spelling. Use
/// [`EntryTypeRegistry::contains`] to check whether the type is registered.
///
/// # Examples
///
/// ```
/// use vfs_storage::EntryType;
///
/// let image = EntryType::try_from("media:image.png")?;
/// assert_eq!(image.as_str(), "media:image.png");
/// assert_eq!("core:file".parse::<EntryType>()?, EntryType::file());
/// # Ok::<(), vfs_storage::EntryTypeError>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, AsRef, Display, Into)]
pub struct EntryType(#[as_ref(str)] Arc<str>);

impl EntryType {
    fn core(name: &str) -> Self {
        Self(format!("{CORE_NAMESPACE}{ENTRY_TYPE_SEPARATOR}{name}").into())
    }

    /// Returns `core:entry`, the root of every type hierarchy.
    pub fn entry() -> Self {
        Self::core("entry")
    }

    /// Returns `core:file`, the built-in file type.
    pub fn file() -> Self {
        Self::core("file")
    }

    /// Returns `core:directory`, the built-in directory type.
    pub fn directory() -> Self {
        Self::core("directory")
    }

    /// Returns `core:symlink`, the built-in symbolic link type.
    pub fn symlink() -> Self {
        Self::core("symlink")
    }

    /// Borrows the complete identifier with its original spelling.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for EntryType {
    type Error = EntryTypeError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        validate_entry_type(value)?;
        Ok(Self(value.into()))
    }
}

impl FromStr for EntryType {
    type Err = EntryTypeError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::try_from(value)
    }
}

/// A validated hierarchy of built-in and custom entry types.
///
/// Every type except [`EntryType::entry()`] has exactly one parent.
/// The built-in file, directory, and symbolic link types are direct children
/// of the root.
#[derive(Debug)]
pub struct EntryTypeRegistry {
    parents: HashMap<EntryType, Option<EntryType>>,
}

impl EntryTypeRegistry {
    /// Starts a new registry with no custom types.
    pub fn builder() -> EntryTypeRegistryBuilder {
        EntryTypeRegistryBuilder::default()
    }

    /// Returns whether this registry includes `id`.
    pub fn contains(&self, id: &EntryType) -> bool {
        self.parents.contains_key(id)
    }

    /// Borrows the direct parent of `id`, or returns `None` for the root.
    ///
    /// # Errors
    ///
    /// Returns [`EntryTypeRegistryError::UnknownType`] if `id` is unregistered.
    pub fn parent(&self, id: &EntryType) -> Result<Option<&EntryType>, EntryTypeRegistryError> {
        self.parents
            .get(id)
            .map(Option::as_ref)
            .ok_or_else(|| EntryTypeRegistryError::UnknownType(id.clone()))
    }

    /// Returns whether `actual` equals `expected` or inherits from it at any depth.
    ///
    /// # Errors
    ///
    /// Returns [`EntryTypeRegistryError::UnknownType`] if either type is
    /// unregistered, even when the two identifiers are equal.
    pub fn is_a(
        &self,
        actual: &EntryType,
        expected: &EntryType,
    ) -> Result<bool, EntryTypeRegistryError> {
        for id in [actual, expected] {
            if !self.contains(id) {
                return Err(EntryTypeRegistryError::UnknownType(id.clone()));
            }
        }
        let mut current = Some(actual);
        while let Some(id) = current {
            if id == expected {
                return Ok(true);
            }
            current = self.parent(id)?;
        }
        Ok(false)
    }
}

/// Collects custom types and their parents for an [`EntryTypeRegistry`].
///
/// A child may be registered before its parent. [`Self::build`] validates
/// the complete hierarchy after all registrations.
#[derive(Debug, Default)]
pub struct EntryTypeRegistryBuilder {
    definitions: Vec<(EntryType, EntryType)>,
}

impl EntryTypeRegistryBuilder {
    /// Records `parent` as the direct parent of `id` for validation at build time.
    pub fn register(&mut self, id: EntryType, parent: EntryType) {
        self.definitions.push((id, parent));
    }

    /// Combines the collected definitions with the built-in types.
    ///
    /// # Errors
    ///
    /// Returns an [`EntryTypeRegistryError`] if a definition uses the reserved
    /// `core` namespace, repeats an identifier, refers to an unknown parent,
    /// or forms an inheritance cycle.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfs_storage::{EntryType, EntryTypeRegistry};
    ///
    /// let image = EntryType::try_from("media:image")?;
    /// let png = EntryType::try_from("media:png")?;
    /// let mut builder = EntryTypeRegistry::builder();
    /// builder.register(png.clone(), image.clone());
    /// builder.register(image.clone(), EntryType::file());
    ///
    /// let registry = builder.build()?;
    /// assert_eq!(registry.parent(&png)?, Some(&image));
    /// assert!(registry.is_a(&png, &EntryType::file())?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn build(self) -> Result<EntryTypeRegistry, EntryTypeRegistryError> {
        let root = EntryType::entry();
        let mut parents = HashMap::from([
            (root.clone(), None),
            (EntryType::file(), Some(root.clone())),
            (EntryType::directory(), Some(root.clone())),
            (EntryType::symlink(), Some(root)),
        ]);
        for (id, parent) in self.definitions {
            if id.as_str().split(ENTRY_TYPE_SEPARATOR).next() == Some(CORE_NAMESPACE) {
                return Err(EntryTypeRegistryError::ReservedNamespace(id));
            }
            if parents.contains_key(&id) {
                return Err(EntryTypeRegistryError::Duplicate(id));
            }
            parents.insert(id, Some(parent));
        }
        validate_inheritance(&parents)?;
        Ok(EntryTypeRegistry { parents })
    }
}

/// Reasons why a string cannot be parsed as an [`EntryType`].
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum EntryTypeError {
    /// The identifier is empty.
    #[error("entry-type cannot be empty")]
    Empty,
    /// The complete identifier exceeds [`MAX_ENTRY_TYPE_BYTES`] bytes.
    #[error("entry-type exceeds {MAX_ENTRY_TYPE_BYTES} bytes")]
    TooLong,
    /// The identifier has no colon separating the namespace and name.
    #[error("entry-type must have the form namespace{s}name", s = ENTRY_TYPE_SEPARATOR)]
    InvalidFormat,
    /// The namespace is empty or contains a disallowed character.
    #[error("invalid entry-type namespace")]
    InvalidNamespace,
    /// The name is empty or contains a disallowed character, including a second colon.
    #[error("invalid entry-type name")]
    InvalidName,
}

/// Errors produced when building or querying an [`EntryTypeRegistry`].
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum EntryTypeRegistryError {
    /// The same custom identifier was registered more than once.
    #[error("duplicate entry type: {0}")]
    Duplicate(EntryType),
    /// A custom definition uses the built-in `core` namespace.
    #[error("reserved namespace: {0}")]
    ReservedNamespace(EntryType),
    /// A query refers to an unregistered identifier.
    #[error("unknown entry type: {0}")]
    UnknownType(EntryType),
    /// A registered type refers to a parent missing from the hierarchy.
    #[error("unknown parent {parent} for entry type {id}")]
    UnknownParent {
        /// The registered child.
        id: EntryType,
        /// The missing parent.
        parent: EntryType,
    },
    /// The reported type inherits from itself directly or indirectly.
    #[error("inheritance cycle involving {0}")]
    InheritanceCycle(EntryType),
}

fn validate_entry_type(value: &str) -> Result<(), EntryTypeError> {
    if value.is_empty() {
        return Err(EntryTypeError::Empty);
    }
    if value.len() > MAX_ENTRY_TYPE_BYTES {
        return Err(EntryTypeError::TooLong);
    }

    let (namespace, name) = value
        .split_once(ENTRY_TYPE_SEPARATOR)
        .ok_or(EntryTypeError::InvalidFormat)?;
    if !valid_segment(namespace) {
        return Err(EntryTypeError::InvalidNamespace);
    }
    if !valid_segment(name) {
        return Err(EntryTypeError::InvalidName);
    }
    Ok(())
}

fn valid_segment(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn validate_inheritance(
    parents: &HashMap<EntryType, Option<EntryType>>,
) -> Result<(), EntryTypeRegistryError> {
    let mut validated = HashSet::new();

    for id in parents.keys() {
        let mut current = id;
        let mut visiting = HashSet::new();
        while !validated.contains(current) {
            if !visiting.insert(current) {
                return Err(EntryTypeRegistryError::InheritanceCycle(current.clone()));
            }
            let Some(Some(parent)) = parents.get(current) else {
                break;
            };
            if !parents.contains_key(parent) {
                return Err(EntryTypeRegistryError::UnknownParent {
                    id: current.clone(),
                    parent: parent.clone(),
                });
            }
            current = parent;
        }
        validated.extend(visiting);
    }
    Ok(())
}
