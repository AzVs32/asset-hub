use syn::{Data, DataStruct, DeriveInput, Field, Fields, Generics, Ident, Token, Type, Visibility};

pub(crate) struct IdInput<'a> {
    pub(crate) name: &'a Ident,
    pub(crate) generics: &'a Generics,
    pub(crate) value: &'a Type,
    pub(crate) capabilities: Capabilities,
}

impl<'a> IdInput<'a> {
    pub(crate) fn parse(input: &'a DeriveInput) -> syn::Result<Self> {
        let field = private_field(input)?;
        Ok(Self {
            name: &input.ident,
            generics: &input.generics,
            value: &field.ty,
            capabilities: parse_capabilities(input)?,
        })
    }
}

#[derive(Default)]
pub(crate) struct Capabilities {
    pub(crate) generate: bool,
    pub(crate) display: bool,
    pub(crate) parse: bool,
    pub(crate) deref: bool,
    pub(crate) as_ref: bool,
}

fn private_field(input: &DeriveInput) -> syn::Result<&Field> {
    let Data::Struct(DataStruct {
        fields: Fields::Unnamed(fields),
        ..
    }) = &input.data
    else {
        return Err(syn::Error::new_spanned(
            input,
            "Id requires a tuple struct with one private field",
        ));
    };
    let field = fields
        .unnamed
        .first()
        .filter(|_| fields.unnamed.len() == 1)
        .ok_or_else(|| syn::Error::new_spanned(fields, "Id requires exactly one field"))?;
    field.modifiers.require_empty()?;
    if !matches!(field.vis, Visibility::Inherited) {
        return Err(syn::Error::new_spanned(
            &field.vis,
            "the ID field must be private to protect validation",
        ));
    }
    if let Some(attribute) = field
        .attrs
        .iter()
        .find(|attribute| attribute.path().is_ident("id"))
    {
        return Err(syn::Error::new_spanned(
            attribute,
            "place #[id(...)] on the struct, not the field",
        ));
    }
    Ok(field)
}

fn parse_capabilities(input: &DeriveInput) -> syn::Result<Capabilities> {
    let mut capabilities = Capabilities::default();
    for attribute in input
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("id"))
    {
        attribute.parse_nested_meta(|meta| {
            let flag = if meta.path.is_ident("generate") {
                &mut capabilities.generate
            } else if meta.path.is_ident("display") {
                &mut capabilities.display
            } else if meta.path.is_ident("parse") {
                &mut capabilities.parse
            } else if meta.path.is_ident("as_ref") {
                &mut capabilities.as_ref
            } else if meta.path.is_ident("deref") {
                &mut capabilities.deref
            } else {
                return Err(meta.error(
                    "unknown Id option; expected `generate`, `display`, `parse`, `as_ref` or `deref`",
                ));
            };
            if *flag {
                return Err(meta.error("duplicate Id capability"));
            }
            if meta.input.peek(Token![=]) || meta.input.peek(syn::token::Paren) {
                return Err(meta.error("Id capabilities are bare flags, for example #[id(deref)]"));
            }
            *flag = true;
            Ok(())
        })?;
    }
    if !capabilities.generate
        && !capabilities.display
        && !capabilities.parse
        && !capabilities.as_ref
        && !capabilities.deref
    {
        return Err(syn::Error::new(
            input.ident.span(),
            "Id requires at least one capability: generate, display, parse, as_ref or deref",
        ));
    }
    Ok(capabilities)
}
