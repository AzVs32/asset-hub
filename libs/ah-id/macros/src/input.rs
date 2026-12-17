use proc_macro2::Span;
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{
    Attribute, Data, DeriveInput, Field, Fields, Generics, Ident, Meta, Token, Type, Visibility,
};

pub(crate) struct IdInput<'a> {
    pub(crate) name: &'a Ident,
    pub(crate) generics: &'a Generics,
    pub(crate) value: &'a Type,
    pub(crate) capabilities: Capabilities,
    pub(crate) deprecated_id_span: Option<Span>,
}

impl<'a> IdInput<'a> {
    pub(crate) fn parse(input: &'a DeriveInput) -> syn::Result<Self> {
        let field = single_field(input)?;

        // An explicit #[ah_id] leaves all #[id] attributes to other derives.
        let has_ah_id = input.attrs.iter().any(|attr| attr.path().is_ident("ah_id"));
        let attribute_name = if has_ah_id { "ah_id" } else { "id" };
        let mut attributes = input
            .attrs
            .iter()
            .filter(|attr| attr.path().is_ident(attribute_name))
            .peekable();
        let first_attribute = attributes.peek().copied();
        let mut errors = field_errors(field, has_ah_id);
        let capabilities = Capabilities::parse(attributes, &mut errors);

        if let Some(error) = errors {
            return Err(error);
        }
        if capabilities.is_empty() {
            let message = "Id requires at least one capability in #[ah_id(...)]: generate, display, parse, as_ref or deref";
            return Err(match first_attribute {
                Some(attr) => syn::Error::new_spanned(attr, message),
                None => syn::Error::new(input.ident.span(), message),
            });
        }

        let deprecated_id_span = first_attribute
            .filter(|_| !has_ah_id)
            .map(|attr| attr.path().span());
        Ok(Self {
            name: &input.ident,
            generics: &input.generics,
            value: &field.ty,
            capabilities,
            deprecated_id_span,
        })
    }
}

fn combine(errors: &mut Option<syn::Error>, error: syn::Error) {
    match errors {
        Some(previous) => previous.combine(error),
        None => *errors = Some(error),
    }
}

fn single_field(input: &DeriveInput) -> syn::Result<&Field> {
    let tuple_required =
        |span| syn::Error::new(span, "Id requires a tuple struct with one private field");
    let fields = match &input.data {
        Data::Enum(data) => return Err(tuple_required(data.enum_token.span)),
        Data::Union(data) => return Err(tuple_required(data.union_token.span)),
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => return Err(tuple_required(fields.brace_token.span.open())),
            Fields::Unit => return Err(tuple_required(input.ident.span())),
            Fields::Unnamed(fields) => fields,
        },
    };
    let mut iter = fields.unnamed.iter();
    let field = iter.next().ok_or_else(|| {
        syn::Error::new_spanned(fields, "Id requires exactly one field (found none)")
    })?;
    if let Some(extra) = iter.next() {
        return Err(syn::Error::new_spanned(
            extra,
            "Id requires exactly one field (unexpected extra field)",
        ));
    }
    Ok(field)
}

fn field_errors(field: &Field, has_ah_id: bool) -> Option<syn::Error> {
    let mut errors = field.modifiers.require_empty().err();
    if !matches!(field.vis, Visibility::Inherited) {
        combine(
            &mut errors,
            syn::Error::new_spanned(
                &field.vis,
                "the ID field must be private to protect validation",
            ),
        );
    }
    for attr in field
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("ah_id") || (!has_ah_id && attr.path().is_ident("id")))
    {
        combine(
            &mut errors,
            syn::Error::new_spanned(attr, "place #[ah_id(...)] on the struct, not the field"),
        );
    }
    errors
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Capabilities {
    pub(crate) generate: bool,
    pub(crate) display: bool,
    pub(crate) parse: bool,
    pub(crate) deref: bool,
    pub(crate) as_ref: bool,
}

impl Capabilities {
    fn parse<'a>(
        attributes: impl Iterator<Item = &'a Attribute>,
        errors: &mut Option<syn::Error>,
    ) -> Self {
        let mut capabilities = Self::default();
        for attribute in attributes {
            let Meta::List(list) = &attribute.meta else {
                combine(
                    errors,
                    syn::Error::new_spanned(
                        attribute,
                        "expected attribute arguments in parentheses: #[ah_id(...)]",
                    ),
                );
                continue;
            };
            let result = list.parse_nested_meta(|meta| {
                // Only resume at a known flag boundary. Otherwise let syn stop this attribute.
                let at_boundary = meta.input.is_empty() || meta.input.peek(Token![,]);
                match capabilities.parse_flag(meta) {
                    Err(error) if at_boundary => {
                        combine(errors, error);
                        Ok(())
                    }
                    result => result,
                }
            });
            if let Err(error) = result {
                combine(errors, error);
            }
        }
        capabilities
    }

    fn parse_flag(&mut self, meta: syn::meta::ParseNestedMeta<'_>) -> syn::Result<()> {
        let flag = if meta.path.is_ident("generate") {
            &mut self.generate
        } else if meta.path.is_ident("display") {
            &mut self.display
        } else if meta.path.is_ident("parse") {
            &mut self.parse
        } else if meta.path.is_ident("as_ref") {
            &mut self.as_ref
        } else if meta.path.is_ident("deref") {
            &mut self.deref
        } else {
            return Err(syn::Error::new_spanned(
                &meta.path,
                format!(
                    "unknown Id option `{}`; expected `generate`, `display`, `parse`, `as_ref` or `deref`",
                    meta.path.to_token_stream()
                ),
            ));
        };
        if *flag {
            return Err(meta.error(format!(
                "duplicate Id capability `{}`",
                meta.path.to_token_stream()
            )));
        }
        if meta.input.peek(Token![=]) || meta.input.peek(syn::token::Paren) {
            return Err(meta.input.error(format!(
                "Id capabilities are bare flags, use #[ah_id({})]",
                meta.path.to_token_stream()
            )));
        }
        if !meta.input.is_empty() && !meta.input.peek(Token![,]) {
            return Err(meta.input.error("expected `,` between Id capabilities"));
        }
        *flag = true;
        Ok(())
    }

    fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{Capabilities, IdInput};

    fn parse(attrs: &str) -> syn::Result<Capabilities> {
        let input = syn::parse_str(&format!("{attrs} struct Id(u32);"))?;
        IdInput::parse(&input).map(|id| id.capabilities)
    }

    fn assert_rejected(attrs: &str, expected: &str) {
        let result = parse(attrs);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(expected)),
            "{attrs}: expected {expected}, got {result:?}"
        );
    }

    #[test]
    fn every_nonempty_combination_selects_only_its_own_flags() -> syn::Result<()> {
        let flags = ["generate", "display", "parse", "as_ref", "deref"];
        for mask in 1..(1 << flags.len()) {
            let selected: Vec<_> = flags
                .iter()
                .enumerate()
                .filter_map(|(i, &name)| (mask & (1 << i) != 0).then_some(name))
                .collect();
            let attrs = format!("#[ah_id({})]", selected.join(", "));
            assert_eq!(
                parse(&attrs)?,
                Capabilities {
                    generate: selected.contains(&"generate"),
                    display: selected.contains(&"display"),
                    parse: selected.contains(&"parse"),
                    as_ref: selected.contains(&"as_ref"),
                    deref: selected.contains(&"deref"),
                },
                "{attrs}"
            );
        }
        Ok(())
    }

    #[test]
    fn combines_attributes_and_ignores_unrelated_ones() -> syn::Result<()> {
        assert_eq!(
            parse("#[ah_id(generate)] #[allow(dead_code)] #[ah_id(display,)]")?,
            parse("#[ah_id(generate, display)]")?
        );
        assert_eq!(
            parse("#[ah_id()] #[ah_id(parse)]")?,
            parse("#[ah_id(parse)]")?
        );
        Ok(())
    }

    #[test]
    fn explicit_ah_id_never_merges_or_falls_back_to_id() -> syn::Result<()> {
        for attrs in [
            "#[id(parse)] #[ah_id(display)]",
            "#[ah_id(display)] #[id(parse)]",
        ] {
            assert_eq!(parse(attrs)?, parse("#[ah_id(display)]")?);
        }
        assert_rejected("#[id(parse)] #[ah_id()]", "at least one capability");
        assert_rejected("#[ah_id(typo)] #[id(parse)]", "unknown Id option");
        Ok(())
    }

    #[test]
    fn legacy_options_still_validate_and_suggest_ah_id() -> syn::Result<()> {
        assert_rejected("#[id]", "#[ah_id(...)]");
        assert_rejected("#[id = true]", "#[ah_id(...)]");
        assert_rejected("#[id(parse)] #[id(parse)]", "duplicate Id capability");
        assert_rejected("#[id(display = true)]", "#[ah_id(display)]");
        for source in [
            "#[id(parse)] struct Id(#[id(display)] u32);",
            "#[id(parse)] struct Id(#[ah_id(display)] u32);",
        ] {
            let errors = diagnostics(source)?;
            assert_eq!(errors, ["place #[ah_id(...)] on the struct, not the field"]);
        }
        Ok(())
    }

    #[test]
    fn rejects_empty_selections() {
        for attrs in ["", "#[ah_id()]", "#[ah_id()] #[ah_id()]"] {
            assert_rejected(attrs, "at least one capability");
        }
    }

    #[test]
    fn rejects_duplicates_within_and_across_attributes() {
        assert_rejected("#[ah_id(parse, parse)]", "duplicate Id capability");
        assert_rejected(
            "#[ah_id(parse)] #[ah_id(display, parse)]",
            "duplicate Id capability",
        );
    }

    #[test]
    fn rejects_arguments_on_flags() {
        assert_rejected("#[ah_id(generate = true)]", "bare flags");
        assert_rejected("#[ah_id(display(value))]", "bare flags");
    }

    fn diagnostics(source: &str) -> syn::Result<Vec<String>> {
        let input = syn::parse_str(source)?;
        Ok(IdInput::parse(&input)
            .err()
            .into_iter()
            .flatten()
            .map(|error| error.to_string())
            .collect())
    }

    #[test]
    fn combines_independent_field_and_option_errors() -> syn::Result<()> {
        let errors = diagnostics(
            "#[ah_id(parse, missing, parse)] #[ah_id(other, parse)]
             struct Id(#[ah_id(display)] #[ah_id(as_ref)] pub(crate) u32);",
        )?;
        assert_eq!(errors.len(), 7);
        assert!(errors[0].contains("field must be private"));
        assert!(errors[1..3].iter().all(|e| e.contains("on the struct")));
        assert!(errors[3].contains("unknown Id option `missing`"));
        for flag in ["generate", "display", "parse", "as_ref", "deref"] {
            assert!(errors[3].contains(flag));
        }
        assert!(errors[4].contains("duplicate Id capability `parse`"));
        assert!(errors[5].contains("unknown Id option `other`"));
        assert_eq!(errors[4], errors[6]);
        Ok(())
    }

    #[test]
    fn stops_at_invalid_syntax_but_checks_later_attributes() -> syn::Result<()> {
        let errors = diagnostics(
            "#[ah_id(display = true, broken)] #[ah_id(parse display)]
             #[ah_id(display, parse, typo)] struct Id(u32);",
        )?;
        assert_eq!(errors.len(), 3);
        assert!(errors[0].contains("#[ah_id(display)]"));
        assert!(errors[1].contains("expected `,`"));
        assert!(errors[2].contains("unknown Id option `typo`"));
        Ok(())
    }

    #[test]
    fn malformed_or_misplaced_flags_do_not_also_report_missing_flags() -> syn::Result<()> {
        for source in [
            "struct Id(#[ah_id(parse)] u32);",
            "#[ah_id(typo)] struct Id(u32);",
            "#[ah_id(parse(value))] struct Id(u32);",
        ] {
            let errors = diagnostics(source)?;
            assert_eq!(errors.len(), 1);
            assert!(!errors[0].contains("at least one capability"));
        }
        Ok(())
    }

    #[test]
    fn reports_the_first_invalid_flag_in_source_order() {
        assert_rejected("#[ah_id(unknown, parse, parse)]", "unknown Id option");
        assert_rejected(
            "#[ah_id(parse, parse)] #[ah_id(unknown)]",
            "duplicate Id capability",
        );
    }
}
