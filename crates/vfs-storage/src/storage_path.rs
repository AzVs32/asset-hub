use derive_more::{AsRef, Display, Into};
use std::str::FromStr;
use thiserror::Error;

use crate::{MAX_PATH_BYTES, PATH_SEPARATOR, PathSegment, PathSegmentError};

/// A relative path of at most [`MAX_PATH_BYTES`] UTF-8 bytes.
///
/// The empty string denotes the [root](Self::root). Each [`PathSegment`]
/// in a nonempty path is separated from the next by a single `/`. Leading,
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

    /// Iterates over borrowed segments in path order or in reverse with `rev()`.
    /// The root has no segments.
    pub fn segments(&self) -> impl DoubleEndedIterator<Item = &str> {
        self.0.split_terminator(PATH_SEPARATOR)
    }

    /// Appends all segments of `path` without changing either input.
    ///
    /// Joining with [`Self::root`] on either side returns the other path.
    /// Two nonempty paths are joined with a single `/`.
    ///
    /// # Errors
    ///
    /// Returns [`StoragePathError::TooLong`] if the result, including the
    /// separator when needed, exceeds [`MAX_PATH_BYTES`] bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use vfs_storage::{PathSegment, StoragePath, StoragePathError};
    ///
    /// let base = StoragePath::try_from("public/images")?;
    /// let album = base.join(&"trips/2026".parse()?)?;
    /// assert_eq!(album.as_str(), "public/images/trips/2026");
    ///
    /// let name = PathSegment::try_from("photo.png")?;
    /// let file = album.join(&StoragePath::from(name))?;
    /// assert_eq!(file.as_str(), "public/images/trips/2026/photo.png");
    /// # Ok::<(), StoragePathError>(())
    /// ```
    pub fn join(&self, path: &Self) -> Result<Self, StoragePathError> {
        if self.is_root() {
            return Ok(path.clone());
        }
        if path.is_root() {
            return Ok(self.clone());
        }
        if self.0.len() + PATH_SEPARATOR.len_utf8() + path.0.len() > MAX_PATH_BYTES {
            return Err(StoragePathError::TooLong);
        }
        Ok(Self(format!("{self}{PATH_SEPARATOR}{path}")))
    }

    /// Returns the parent path, or `None` for the root.
    /// The parent of a single segment is the root.
    pub fn parent(&self) -> Option<Self> {
        self.split_name().map(|(p, _)| Self(p.to_owned()))
    }

    /// Borrows the final segment, or returns `None` for the root.
    pub fn last_name(&self) -> Option<&str> {
        self.split_name().map(|(_, n)| n)
    }

    fn split_name(&self) -> Option<(&str, &str)> {
        if self.is_root() {
            return None;
        }
        Some(
            self.0
                .rsplit_once(PATH_SEPARATOR)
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

/// Converts a validated name into a single-segment path, reusing its string.
impl From<PathSegment> for StoragePath {
    fn from(segment: PathSegment) -> Self {
        Self(segment.into())
    }
}

/// Errors produced when parsing or joining a [`StoragePath`].
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum StoragePathError {
    /// The path starts with the path separator.
    #[error("storage path cannot be absolute")]
    AbsolutePath,
    /// The path exceeds [`MAX_PATH_BYTES`] UTF-8 bytes including separators.
    #[error("storage path exceeds {max} bytes", max = MAX_PATH_BYTES)]
    TooLong,
    /// A segment failed validation. The inner error gives the reason.
    #[error("storage path contains an invalid segment")]
    InvalidSegment(#[from] PathSegmentError),
}

fn validate_path(value: &str) -> Result<(), StoragePathError> {
    if value == StoragePath::ROOT {
        return Ok(());
    }
    if value.len() > MAX_PATH_BYTES {
        return Err(StoragePathError::TooLong);
    }
    if value.starts_with(PATH_SEPARATOR) {
        return Err(StoragePathError::AbsolutePath);
    }
    for segment in value.split(PATH_SEPARATOR) {
        PathSegment::validate(segment)?;
    }
    Ok(())
}
