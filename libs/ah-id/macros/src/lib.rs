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
/// Use `#[ah_id(...)]` on the struct to select at least one of `generate`,
/// `display`, `parse`, `as_ref` and `deref`. See `ah_id::Id` for details.
///
/// The deprecated `#[id(...)]` spelling is recognized only if the struct has
/// no `#[ah_id(...)]` attribute.
#[proc_macro_derive(Id, attributes(ah_id, id))]
pub fn derive_id(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    IdInput::parse(&input)
        .and_then(expand::expand)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
