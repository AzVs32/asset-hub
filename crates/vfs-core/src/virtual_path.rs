use derive_more::{AsRef, Display, Into};
use std::str::FromStr;
use thiserror::Error;
use vfs_storage::{MAX_PATH_BYTES, PATH_SEPARATOR, PathSegment, PathSegmentError};

/// An absolute path in the virtual filesystem, rooted at `/`.
///
/// Each [`PathSegment`] follows a single slash. Parsing rejects empty segments,
/// including a trailing slash outside the root, and preserves the input spelling.
/// The leading slash counts toward the [`MAX_PATH_BYTES`] UTF-8 byte limit.
///
/// # Examples
///
/// ```
/// use vfs_core::{VirtualPath, VirtualPathError};
/// use vfs_storage::PathSegment;
///
/// let photos: VirtualPath = "/photos".parse()?;
/// let image = photos.join(&PathSegment::try_from("海边.jpg")?)?;
/// assert_eq!(image.as_str(), "/photos/海边.jpg");
/// assert_eq!(image.strip_prefix(&photos), Some("海边.jpg"));
/// # Ok::<(), VirtualPathError>(())
/// ```
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, AsRef, Display, Into)]
pub struct VirtualPath(#[as_ref(str)] String);

impl VirtualPath {
    /// Returns the virtual root.
    pub fn root() -> Self {
        Self(PATH_SEPARATOR.to_string())
    }

    /// Returns whether this path is the virtual root.
    pub fn is_root(&self) -> bool {
        self.0.len() == PATH_SEPARATOR.len_utf8()
    }

    /// Borrows the complete absolute path.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Iterates over names in either direction. The root has no segments.
    pub fn segments(&self) -> impl DoubleEndedIterator<Item = &str> {
        self.0[PATH_SEPARATOR.len_utf8()..].split_terminator(PATH_SEPARATOR)
    }

    /// Borrows the final segment, or returns `None` for the root.
    pub fn last_name(&self) -> Option<&str> {
        self.segments().next_back()
    }

    /// Returns the immediate parent, or `None` for the root.
    pub fn parent(&self) -> Option<Self> {
        match self.0.rsplit_once(PATH_SEPARATOR)? {
            (_, "") => None,
            ("", _) => Some(Self::root()),
            (parent, _) => Some(Self(parent.to_owned())),
        }
    }

    /// Appends one validated segment without changing this path.
    ///
    /// # Errors
    ///
    /// Returns [`VirtualPathError::TooLong`] if the result exceeds [`MAX_PATH_BYTES`].
    pub fn join(&self, segment: &PathSegment) -> Result<Self, VirtualPathError> {
        let base = if self.is_root() { "" } else { self.as_str() };
        if base.len() + PATH_SEPARATOR.len_utf8() + segment.as_str().len() > MAX_PATH_BYTES {
            return Err(VirtualPathError::TooLong);
        }
        Ok(Self(format!("{base}{PATH_SEPARATOR}{segment}")))
    }

    /// Borrows the relative suffix after a whole-segment prefix.
    ///
    /// An exact match yields `Some("")`. For example, `/docs` matches
    /// `/docs/report` but does not match `/docs-old`.
    pub fn strip_prefix(&self, prefix: &Self) -> Option<&str> {
        let suffix = self.0.strip_prefix(prefix.as_str())?;
        if prefix.is_root() || suffix.is_empty() {
            Some(suffix)
        } else {
            suffix.strip_prefix(PATH_SEPARATOR)
        }
    }

    fn validate(value: &str) -> Result<(), VirtualPathError> {
        let tail = value
            .strip_prefix(PATH_SEPARATOR)
            .ok_or(VirtualPathError::RelativePath)?;
        if value.len() > MAX_PATH_BYTES {
            return Err(VirtualPathError::TooLong);
        }
        if tail.is_empty() {
            return Ok(());
        }
        for segment in tail.split(PATH_SEPARATOR) {
            PathSegment::validate(segment)?;
        }
        Ok(())
    }
}

impl TryFrom<&str> for VirtualPath {
    type Error = VirtualPathError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::validate(value)?;
        Ok(Self(value.to_owned()))
    }
}

impl TryFrom<String> for VirtualPath {
    type Error = VirtualPathError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::validate(&value)?;
        Ok(Self(value))
    }
}

impl FromStr for VirtualPath {
    type Err = VirtualPathError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::try_from(value)
    }
}

/// Errors encountered when parsing or extending a [`VirtualPath`].
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum VirtualPathError {
    /// The input is empty or lacks the leading slash.
    #[error("virtual path must start with '/'")]
    RelativePath,
    /// The complete path, including all slashes, exceeds [`MAX_PATH_BYTES`].
    #[error("virtual path exceeds {max} bytes", max = MAX_PATH_BYTES)]
    TooLong,
    /// A path segment failed validation.
    #[error("virtual path contains an invalid segment")]
    InvalidSegment(#[from] PathSegmentError),
}
