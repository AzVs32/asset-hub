use crate::input::IdInput;
use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::{Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::{Generics, Ident, WherePredicate, ext::IdentExt, parse::Parser, parse_quote};

pub(crate) fn expand(input: IdInput<'_>) -> syn::Result<TokenStream> {
    let capabilities = &input.capabilities;
    let mut output = TokenStream::new();

    if let Some(span) = input.deprecated_id_span {
        output.extend(expand_deprecated_id(span));
    }

    if capabilities.deref {
        output.extend(expand_deref(&input));
    }
    if capabilities.as_ref {
        output.extend(expand_as_ref(&input));
    }
    if capabilities.generate {
        output.extend(expand_generate(&input)?);
    }
    if capabilities.display {
        output.extend(expand_display(&input));
    }
    if capabilities.parse {
        output.extend(expand_parse(&input));
    }

    Ok(output)
}

fn expand_deprecated_id(span: Span) -> TokenStream {
    quote_spanned! {span=>
        const _: () = {
            #[deprecated(note = "use #[ah_id(...)] instead of #[id(...)]")]
            const LEGACY_ID_ATTRIBUTE: () = ();

            LEGACY_ID_ATTRIBUTE
        };
    }
}

// Each capability extends a fresh copy of the struct's original bounds.
fn with_bound(generics: &Generics, predicate: WherePredicate) -> Generics {
    let mut generics = generics.clone();
    generics.make_where_clause().predicates.push(predicate);
    generics
}

fn expand_deref(input: &IdInput<'_>) -> TokenStream {
    let name = input.name;
    let value = input.value;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    quote! {
        impl #impl_generics ::core::ops::Deref for #name #type_generics #where_clause {
            type Target = #value;

            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }
    }
}

fn expand_as_ref(input: &IdInput<'_>) -> TokenStream {
    let name = input.name;
    let value = input.value;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    quote! {
        impl #impl_generics ::core::convert::AsRef<#value> for #name #type_generics #where_clause {
            fn as_ref(&self) -> &#value {
                &self.0
            }
        }
    }
}

fn expand_generate(input: &IdInput<'_>) -> syn::Result<TokenStream> {
    let name = input.name;
    let value = input.value;
    let runtime = runtime_path(name.span())?;
    let generics = with_bound(input.generics, parse_quote!(#value: #runtime::Generate));
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    Ok(quote! {
        // Identity generation is explicit; there is no default identity.
        #[allow(clippy::new_without_default)]
        impl #impl_generics #name #type_generics #where_clause {
            /// Generate a fresh identity using the wrapped value type.
            pub fn new() -> Self {
                <Self as #runtime::Generate>::generate()
            }
        }

        impl #impl_generics #runtime::Generate for #name #type_generics #where_clause {
            fn generate() -> Self {
                Self(<#value as #runtime::Generate>::generate())
            }
        }
    })
}

fn expand_display(input: &IdInput<'_>) -> TokenStream {
    let name = input.name;
    let value = input.value;
    let generics = with_bound(input.generics, parse_quote!(#value: ::core::fmt::Display));
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    quote! {
        impl #impl_generics ::core::fmt::Display for #name #type_generics #where_clause {
            fn fmt(&self, __ah_id_f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                ::core::fmt::Display::fmt(&self.0, __ah_id_f)
            }
        }
    }
}

fn expand_parse(input: &IdInput<'_>) -> TokenStream {
    let name = input.name;
    let value = input.value;
    let generics = with_bound(input.generics, parse_quote!(#value: ::core::str::FromStr));
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    quote! {
        impl #impl_generics ::core::str::FromStr for #name #type_generics #where_clause {
            type Err = <#value as ::core::str::FromStr>::Err;

            fn from_str(__ah_id_value: &str) -> ::core::result::Result<Self, Self::Err> {
                <#value as ::core::str::FromStr>::from_str(__ah_id_value).map(Self)
            }
        }

        impl #impl_generics ::core::convert::TryFrom<&str> for #name #type_generics #where_clause {
            type Error = <#value as ::core::str::FromStr>::Err;

            fn try_from(__ah_id_value: &str) -> ::core::result::Result<Self, Self::Error> {
                __ah_id_value.parse()
            }
        }

        impl #impl_generics ::core::convert::TryFrom<::std::string::String> for #name #type_generics #where_clause {
            type Error = <#value as ::core::str::FromStr>::Err;

            fn try_from(__ah_id_value: ::std::string::String) -> ::core::result::Result<Self, Self::Error> {
                __ah_id_value.parse()
            }
        }
    }
}

fn runtime_path(span: Span) -> syn::Result<TokenStream> {
    let runtime = crate_name("ah-id").map_err(|error| {
        syn::Error::new(
            span,
            format!("cannot resolve `ah-id` for #[ah_id(generate)] ({error})"),
        )
    })?;
    match runtime {
        // Also works in integration tests and examples within the ah-id package.
        FoundCrate::Itself => Ok(quote!(::ah_id)),
        FoundCrate::Name(name) => {
            let mut ident = Ident::parse_any.parse_str(&name).map_err(|_| {
                syn::Error::new(
                    span,
                    format!("invalid Rust identifier for the `ah-id` dependency: `{name}`"),
                )
            })?;
            ident.set_span(span);
            Ok(quote!(::#ident))
        }
    }
}
