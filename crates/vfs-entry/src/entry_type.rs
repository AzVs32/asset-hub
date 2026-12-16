use derive_more::{AsRef, Display, Into};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::Arc;
use thiserror::Error;
use vfs_storage::{StorageKind, StorageKindRegistry};

/// Maximum length of an [`EntryType`] in bytes, including the colon.
pub const MAX_ENTRY_TYPE_BYTES: usize = 64;
const ENTRY_TYPE_SEPARATOR: char = ':';
const ENTRY_CORE_NAMESPACE: &str = "core";

/// A case-sensitive `namespace:name` identifier of at most [`MAX_ENTRY_TYPE_BYTES`] bytes.
///
/// Both parts must be nonempty and may contain ASCII letters, digits, `.`, `-`,
/// and `_`. Both `try_from` and `str::parse` check the spelling. Use
/// [`EntryTypeRegistry::contains`] to check whether the type is registered.
///
/// # Examples
///
/// ```
/// use vfs_entry::EntryType;
///
/// let image = EntryType::try_from("media:image.png")?;
/// assert_eq!(image.as_str(), "media:image.png");
/// assert_eq!("core:file".parse::<EntryType>()?, EntryType::file());
/// # Ok::<(), vfs_entry::EntryTypeError>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, AsRef, Display, Into)]
pub struct EntryType(#[as_ref(str)] Arc<str>);

impl EntryType {
    /// Returns the root entry type for regular files.
    pub fn file() -> Self {
        StorageKind::file().into()
    }

    /// Returns the root entry type for directories.
    pub fn directory() -> Self {
        StorageKind::directory().into()
    }

    /// Returns the root entry type for symbolic links.
    pub fn symlink() -> Self {
        StorageKind::symlink().into()
    }

    /// Borrows the complete identifier with its original spelling.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Borrows the namespace before the colon, preserving its original spelling.
    pub fn namespace(&self) -> &str {
        self.parts().0
    }

    /// Borrows the name after the colon, including any dots.
    pub fn name(&self) -> &str {
        self.parts().1
    }

    fn parts(&self) -> (&str, &str) {
        self.as_str()
            .split_once(ENTRY_TYPE_SEPARATOR)
            .unwrap_or((self.as_str(), ""))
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

/// Reuses the storage kind's identifier without checking registry membership.
impl From<StorageKind> for EntryType {
    fn from(kind: StorageKind) -> Self {
        Self(kind.into())
    }
}

/// Shares the storage kind's identifier without consuming the kind.
impl From<&StorageKind> for EntryType {
    fn from(kind: &StorageKind) -> Self {
        Self::from(kind.clone())
    }
}

#[derive(Clone, Debug)]
struct EntryTypeDefinition {
    // Only roots imported from the storage kind registry have no parent.
    parent: Option<EntryType>,
    // Resolved once at build time so lookups need no parent traversal.
    storage_kind: StorageKind,
}

/// A read-only collection of entry type trees, one per registered [`StorageKind`].
///
/// Each root has the same identifier as its storage kind. Every other type has
/// one direct parent and shares its parent's storage kind.
#[derive(Debug)]
pub struct EntryTypeRegistry {
    types: HashMap<EntryType, EntryTypeDefinition>,
}

impl EntryTypeRegistry {
    /// Starts a builder with no child declarations. [`EntryTypeRegistryBuilder::build`]
    /// imports the roots from the supplied [`StorageKindRegistry`].
    pub fn builder() -> EntryTypeRegistryBuilder {
        EntryTypeRegistryBuilder::default()
    }

    /// Returns whether this entry type is registered.
    pub fn contains(&self, id: &EntryType) -> bool {
        self.types.contains_key(id)
    }

    /// Returns whether `id` is the root supplied by a storage kind.
    ///
    /// # Errors
    ///
    /// Returns [`EntryTypeRegistryError::UnknownType`] if `id` is unregistered.
    pub fn is_root(&self, id: &EntryType) -> Result<bool, EntryTypeRegistryError> {
        Ok(self.definition(id)?.parent.is_none())
    }

    /// Borrows the direct parent of `id`, or returns `None` for a root.
    ///
    /// # Errors
    ///
    /// Returns [`EntryTypeRegistryError::UnknownType`] if `id` is unregistered.
    pub fn parent(&self, id: &EntryType) -> Result<Option<&EntryType>, EntryTypeRegistryError> {
        Ok(self.definition(id)?.parent.as_ref())
    }

    /// Borrows the storage kind at the root of the tree containing `id`.
    ///
    /// # Errors
    ///
    /// Returns [`EntryTypeRegistryError::UnknownType`] if `id` is unregistered.
    pub fn storage_kind(&self, id: &EntryType) -> Result<&StorageKind, EntryTypeRegistryError> {
        Ok(&self.definition(id)?.storage_kind)
    }

    /// Returns whether `actual` equals `expected` or inherits from it at any depth.
    /// Types in separate trees always return `false`.
    ///
    /// # Errors
    ///
    /// Returns [`EntryTypeRegistryError::UnknownType`] if either identifier is
    /// unregistered, even when both identifiers are equal.
    pub fn is_a(
        &self,
        actual: &EntryType,
        expected: &EntryType,
    ) -> Result<bool, EntryTypeRegistryError> {
        let actual_definition = self.definition(actual)?;
        let expected_definition = self.definition(expected)?;
        if actual == expected {
            return Ok(true);
        }
        if actual_definition.storage_kind != expected_definition.storage_kind {
            return Ok(false);
        }

        let mut current = actual_definition.parent.as_ref();
        while let Some(id) = current {
            if id == expected {
                return Ok(true);
            }
            current = self.parent(id)?;
        }
        Ok(false)
    }

    fn definition(&self, id: &EntryType) -> Result<&EntryTypeDefinition, EntryTypeRegistryError> {
        self.types
            .get(id)
            .ok_or_else(|| EntryTypeRegistryError::UnknownType(id.clone()))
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

    /// Imports every registered storage kind as a root and resolves all children.
    ///
    /// # Errors
    ///
    /// Returns [`EntryTypeRegistryError`] if a child redefines a root, uses the
    /// reserved `core` namespace, repeats an identifier, names an unknown parent,
    /// or forms an inheritance cycle.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfs_entry::{EntryType, EntryTypeRegistry};
    /// use vfs_storage::{StorageKind, StorageKindRegistry};
    ///
    /// let database = StorageKind::try_from("database:connection")?;
    /// let mut kinds = StorageKindRegistry::builder();
    /// kinds.register(database.clone());
    /// let kinds = kinds.build()?;
    ///
    /// let sqlite = EntryType::try_from("database:sqlite")?;
    /// let mut types = EntryTypeRegistry::builder();
    /// types.register(sqlite.clone(), EntryType::from(&database));
    /// let registry = types.build(&kinds)?;
    ///
    /// assert_eq!(registry.storage_kind(&sqlite)?, &database);
    /// assert!(!registry.is_a(&sqlite, &EntryType::file())?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn build(
        self,
        storage_kinds: &StorageKindRegistry,
    ) -> Result<EntryTypeRegistry, EntryTypeRegistryError> {
        let mut types = HashMap::new();

        for kind in storage_kinds.iter() {
            let id = EntryType::from(kind);

            types.insert(
                id,
                EntryTypeDefinition {
                    parent: None,
                    storage_kind: kind.clone(),
                },
            );
        }

        let mut parents = HashMap::new();

        for (id, parent) in self.definitions {
            if types.contains_key(&id) {
                return Err(EntryTypeRegistryError::RootConflict(id));
            }

            if id.namespace() == ENTRY_CORE_NAMESPACE {
                return Err(EntryTypeRegistryError::ReservedNamespace(id));
            }

            if parents.contains_key(&id) {
                return Err(EntryTypeRegistryError::Duplicate(id));
            }

            parents.insert(id, parent);
        }

        resolve_inheritance(&parents, &mut types)?;

        Ok(EntryTypeRegistry { types })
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
    /// A custom definition attempts to redefine a storage kind root.
    #[error("entry type conflicts with a storage kind root: {0}")]
    RootConflict(EntryType),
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
    if !valid_entry_type_segment(namespace) {
        return Err(EntryTypeError::InvalidNamespace);
    }
    if !valid_entry_type_segment(name) {
        return Err(EntryTypeError::InvalidName);
    }
    Ok(())
}

fn valid_entry_type_segment(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn resolve_inheritance(
    parents: &HashMap<EntryType, EntryType>,
    types: &mut HashMap<EntryType, EntryTypeDefinition>,
) -> Result<(), EntryTypeRegistryError> {
    for (start, first_parent) in parents {
        if types.contains_key(start) {
            continue;
        }

        let mut visiting = HashSet::new();
        let mut path = Vec::new();

        let mut current = start;
        let mut parent = first_parent;

        // Walk until a root or a previously resolved ancestor supplies the kind.
        let storage_kind = loop {
            if !visiting.insert(current) {
                return Err(EntryTypeRegistryError::InheritanceCycle(current.clone()));
            }

            path.push((current, parent));

            if let Some(definition) = types.get(parent) {
                break definition.storage_kind.clone();
            }

            let next_parent =
                parents
                    .get(parent)
                    .ok_or_else(|| EntryTypeRegistryError::UnknownParent {
                        id: current.clone(),
                        parent: parent.clone(),
                    })?;

            current = parent;
            parent = next_parent;
        };

        // Cache the shared kind while preserving each node's immediate parent.
        for (id, parent) in path {
            types.insert(
                id.clone(),
                EntryTypeDefinition {
                    parent: Some(parent.clone()),
                    storage_kind: storage_kind.clone(),
                },
            );
        }
    }

    Ok(())
}
