//! Derive implementation for the `ah-id` crate.
//!
//! Applications should use the `ah_id::Id` re-export, alongside the value types
//! and `Generate` trait provided by `ah-id`.

use crate::input::IdInput;
use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod expand;
mod input;

/// Derive selected ID capabilities for a tuple struct with one private field.
///
/// Place `#[ah_id(...)]` on the struct and select at least one flag. You can
/// split flags across attributes, but each flag may appear only once.
///
/// # Capabilities
///
/// - `generate` adds `new()` and implements `ah_id::Generate` using the field's
///   `Generate` implementation.
/// - `display` delegates [`std::fmt::Display`] to the field.
/// - `parse` implements [`std::str::FromStr`], `TryFrom<&str>` and
///   `TryFrom<String>` using the field's parser and its original error type.
/// - `as_ref` provides explicit shared access through `AsRef<Field>`.
/// - `deref` implements `Deref<Target = Field>` for shared access to the
///   wrapped value's fields and methods.
///
/// The flags are independent. For example, `deref` does not generate `AsRef`.
/// The macro leaves the struct unchanged and adds no other derives, raw value
/// conversions, mutable accessors or `Default` implementation. Shared access
/// still permits any interior mutability provided by the field.
///
/// # Validation
///
/// Generation and parsing wrap the field value directly, bypassing any
/// handwritten `TryFrom<Field>` implementation. Enforce additional ID rules
/// in the field type or omit the corresponding flags and implement those
/// constructors and conversions manually.
///
/// # Migrating from `#[id(...)]`
///
/// The old spelling still works with one deprecation warning per struct.
/// Migrate all flags on a struct together. Once the struct has an
/// `#[ah_id(...)]` attribute, even an empty `#[ah_id()]`, this derive ignores
/// all `#[id]` attributes on the struct and field.
#[proc_macro_derive(Id, attributes(ah_id, id))]
pub fn derive_id(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    IdInput::parse(&input)
        .and_then(expand::expand)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
