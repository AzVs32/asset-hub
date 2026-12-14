use derive_more::{AsRef, Display, Into};
use std::str::FromStr;
use thiserror::Error;

/// Maximum length of a single [`EntryName`] in UTF-8 bytes.
pub const MAX_ENTRY_NAME_BYTES: usize = 255;
/// Maximum length of a [`StoragePath`] in UTF-8 bytes, including separators.
pub const MAX_PATH_BYTES: usize = 4096;
const SEPARATOR: char = '/';
/// Reserved names are matched against the entire component.
const RESERVED_NAMES: &[&str] = &[".", ".."];
/// These characters are forbidden anywhere in a component.
const FORBIDDEN_CHARS: &[char] = &['\\', ':', '\0'];

/// A single nonempty UTF-8 name of at most [`MAX_ENTRY_NAME_BYTES`] bytes.
///
/// Both `try_from` and `str::parse` reject reserved names and names containing
/// the path separator or a forbidden character. See [`EntryNameError`] for details.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, AsRef, Display, Into)]
pub struct EntryName(#[as_ref(str)] String);

impl EntryName {
    /// Borrows the name with its original spelling.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for EntryName {
    type Error = EntryNameError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        validate_name(value)?;
        Ok(Self(value.to_owned()))
    }
}

impl FromStr for EntryName {
    type Err = EntryNameError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s)
    }
}

/// A relative path of at most [`MAX_PATH_BYTES`] UTF-8 bytes.
///
/// The empty string denotes the [root](Self::root). All other paths consist
/// of valid [`EntryName`] components separated by a single `/`. Leading,
/// trailing, and repeated slashes cause a [`StoragePathError`].
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, AsRef, Display, Into)]
pub struct StoragePath(#[as_ref(str)] String);

impl StoragePath {
    const ROOT: &'static str = "";

    /// Returns the storage root, represented by the empty string.
    pub fn root() -> Self {
        Self(Self::ROOT.to_owned())
    }

    /// Returns whether this path denotes the storage root.
    pub fn is_root(&self) -> bool {
        self.0 == Self::ROOT
    }

    /// Iterates over borrowed components in path order or in reverse with `rev()`.
    /// The root has no components.
    pub fn components(&self) -> impl DoubleEndedIterator<Item = &str> {
        self.0.split_terminator(SEPARATOR)
    }

    /// Returns a new path with one name appended, leaving this path unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`StoragePathError::TooLong`] if the result, including the
    /// separator when needed, would exceed [`MAX_PATH_BYTES`] bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfs_storage::{EntryName, StoragePath};
    ///
    /// let images = StoragePath::try_from("images")?;
    /// let child = images.join(&EntryName::try_from("photo.png")?)?;
    /// assert_eq!(child.as_str(), "images/photo.png");
    /// assert_eq!(child.parent(), Some(images));
    /// # Ok::<(), vfs_storage::StoragePathError>(())
    /// ```
    pub fn join(&self, name: &EntryName) -> Result<Self, StoragePathError> {
        let separator_len = if self.is_root() {
            0
        } else {
            SEPARATOR.len_utf8()
        };
        let extra = separator_len + name.as_str().len();

        if self.0.len() + extra > MAX_PATH_BYTES {
            return Err(StoragePathError::TooLong);
        }

        let path = if self.is_root() {
            name.as_str().to_owned()
        } else {
            format!("{self}{SEPARATOR}{name}")
        };

        Ok(Self(path))
    }

    /// Returns the parent path, or `None` for the root.
    /// The parent of a single component is the root.
    pub fn parent(&self) -> Option<Self> {
        self.split_name().map(|(p, _)| Self(p.to_owned()))
    }

    /// Borrows the final component, or returns `None` for the root.
    pub fn last_name(&self) -> Option<&str> {
        self.split_name().map(|(_, n)| n)
    }

    fn split_name(&self) -> Option<(&str, &str)> {
        if self.is_root() {
            return None;
        }
        Some(
            self.0
                .rsplit_once(SEPARATOR)
                .unwrap_or((Self::ROOT, self.as_str())),
        )
    }

    /// Borrows the complete path, including any separators.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for StoragePath {
    type Error = StoragePathError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        validate_path(value)?;
        Ok(Self(value.to_owned()))
    }
}

impl FromStr for StoragePath {
    type Err = StoragePathError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s)
    }
}

/// Reasons why a string cannot be used as an [`EntryName`].
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum EntryNameError {
    /// The name is empty.
    #[error("entry name cannot be empty")]
    Empty,
    /// The name exceeds [`MAX_ENTRY_NAME_BYTES`] UTF-8 bytes.
    #[error("entry name exceeds {menb} bytes", menb = MAX_ENTRY_NAME_BYTES)]
    TooLong,
    /// The entire name matches a reserved name.
    #[error("entry name cannot be one of {names:?}", names = RESERVED_NAMES)]
    ReservedName,
    /// The name contains the path separator.
    #[error("entry name cannot contain {s:?}", s = SEPARATOR)]
    Separator,
    /// The name contains the reported forbidden character.
    #[error("entry name cannot contain {0:?}")]
    ForbiddenChar(char),
}

/// Errors produced when parsing or joining a [`StoragePath`].
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum StoragePathError {
    /// The path starts with the path separator.
    #[error("storage address cannot be absolute")]
    AbsolutePath,
    /// The path exceeds [`MAX_PATH_BYTES`] UTF-8 bytes including separators.
    #[error("storage address exceeds {mpb} bytes", mpb = MAX_PATH_BYTES)]
    TooLong,
    /// A component failed validation. The inner error gives the reason.
    #[error("storage address contains an invalid component")]
    InvalidComponent(#[from] EntryNameError),
}

fn validate_name(value: &str) -> Result<(), EntryNameError> {
    if value.is_empty() {
        return Err(EntryNameError::Empty);
    }
    if value.len() > MAX_ENTRY_NAME_BYTES {
        return Err(EntryNameError::TooLong);
    }
    if RESERVED_NAMES.contains(&value) {
        return Err(EntryNameError::ReservedName);
    }
    if value.contains(SEPARATOR) {
        return Err(EntryNameError::Separator);
    }
    if let Some(c) = value.chars().find(|c| FORBIDDEN_CHARS.contains(c)) {
        return Err(EntryNameError::ForbiddenChar(c));
    }
    Ok(())
}

fn validate_path(value: &str) -> Result<(), StoragePathError> {
    if value == StoragePath::ROOT {
        return Ok(());
    }
    if value.len() > MAX_PATH_BYTES {
        return Err(StoragePathError::TooLong);
    }
    if value.starts_with(SEPARATOR) {
        return Err(StoragePathError::AbsolutePath);
    }
    for name in value.split(SEPARATOR) {
        validate_name(name)?;
    }
    Ok(())
}
