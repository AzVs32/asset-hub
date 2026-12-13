use crate::{Generate, InvalidIdError};
use std::str::FromStr;

/// A validated 21-character URL-safe NanoID value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NanoId(nid::Nanoid);

#[allow(clippy::new_without_default)]
impl NanoId {
    /// Generate a fresh 21-character NanoID, rather than restoring an existing identity.
    pub fn new() -> Self {
        <Self as Generate>::generate()
    }
}

impl Generate for NanoId {
    fn generate() -> Self {
        Self(nid::Nanoid::new())
    }
}

impl FromStr for NanoId {
    type Err = InvalidIdError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value.parse().map(Self).map_err(|_| InvalidIdError)
    }
}

crate::value_macros::impl_value_traits!(NanoId, nid::Nanoid);
