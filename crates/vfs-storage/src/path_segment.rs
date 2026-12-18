use derive_more::{AsRef, Display, Into};
use std::str::FromStr;
use thiserror::Error;

use crate::{MAX_PATH_SEGMENT_BYTES, PATH_SEPARATOR};

/// Reserved names are matched against the entire segment.
const RESERVED_NAMES: &[&str] = &[".", ".."];
/// These characters are forbidden anywhere in a segment.
const FORBIDDEN_CHARS: &[char] = &[PATH_SEPARATOR, '\0'];

/// A nonempty path segment of at most [`MAX_PATH_SEGMENT_BYTES`] UTF-8 bytes.
///
/// A segment retains its original spelling. The names `.` and `..` are
/// reserved. A segment cannot contain `/` or NUL. Colons and backslashes
/// are ordinary characters in VFS paths.
/// Both `try_from` and `str::parse` apply the same rules as [`Self::validate`].
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, AsRef, Display, Into)]
pub struct PathSegment(#[as_ref(str)] String);

impl PathSegment {
    /// Checks one segment without allocating a string.
    ///
    /// # Errors
    ///
    /// Returns [`PathSegmentError`] for an empty, oversized, or reserved
    /// segment, or one containing `/` or NUL.
    pub fn validate(value: &str) -> Result<(), PathSegmentError> {
        if value.is_empty() {
            return Err(PathSegmentError::Empty);
        }
        if value.len() > MAX_PATH_SEGMENT_BYTES {
            return Err(PathSegmentError::TooLong);
        }
        if RESERVED_NAMES.contains(&value) {
            return Err(PathSegmentError::ReservedName);
        }
        if let Some(c) = value.chars().find(|c| FORBIDDEN_CHARS.contains(c)) {
            return Err(PathSegmentError::ForbiddenChar(c));
        }
        Ok(())
    }

    /// Borrows the segment with its original spelling.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for PathSegment {
    type Error = PathSegmentError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::validate(value)?;
        Ok(Self(value.to_owned()))
    }
}

impl FromStr for PathSegment {
    type Err = PathSegmentError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s)
    }
}

/// Reasons why a string cannot be used as a [`PathSegment`].
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum PathSegmentError {
    /// The segment is empty.
    #[error("path segment cannot be empty")]
    Empty,
    /// The segment exceeds [`MAX_PATH_SEGMENT_BYTES`] UTF-8 bytes.
    #[error("path segment exceeds {max} bytes", max = MAX_PATH_SEGMENT_BYTES)]
    TooLong,
    /// The entire name matches a reserved name.
    #[error("path segment cannot be one of {names:?}", names = RESERVED_NAMES)]
    ReservedName,
    /// Reports the first forbidden character in the segment.
    #[error("path segment cannot contain {0:?}")]
    ForbiddenChar(char),
}
