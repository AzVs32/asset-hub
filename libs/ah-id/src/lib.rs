//! Strongly typed identifiers independent of application and storage concerns.
//!
//! Enable `uuid_v7`, `ulid` or `nanoid` to use the corresponding built-in value
//! type. The default `derive` feature provides `ah_id::Id`. Disable default
//! features to use the values without the derive macro.
//!
//! This example requires `derive` and `uuid_v7`.
//!
//! ```
//! # #[cfg(all(feature = "derive", feature = "uuid_v7"))]
//! # {
//! #[derive(ah_id::Id, Debug, Clone, Copy, PartialEq, Eq)]
//! #[ah_id(generate, display, parse)]
//! pub struct MountId(ah_id::UuidV7);
//!
//! let id = MountId::new();
//! let restored: MountId = id.to_string().parse()?;
//! assert_eq!(restored, id);
//! # }
//! # Ok::<(), ah_id::InvalidIdError>(())
//! ```

extern crate self as ah_id;

mod error;
mod generate;
mod values;

pub use error::InvalidIdError;
pub use generate::Generate;

#[cfg(feature = "derive")]
pub use ah_id_macros::Id;

#[allow(unused_imports)]
pub use values::*;
