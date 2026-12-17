#[cfg(any(feature = "uuid_v7", feature = "ulid", feature = "nanoid"))]
mod macros;

#[cfg(feature = "nanoid")]
mod nanoid;

#[cfg(feature = "ulid")]
mod ulid;

#[cfg(feature = "uuid_v7")]
mod uuid_v7;

#[cfg(feature = "nanoid")]
pub use self::nanoid::NanoId;

#[cfg(feature = "ulid")]
pub use self::ulid::Ulid;

#[cfg(feature = "uuid_v7")]
pub use self::uuid_v7::UuidV7;
