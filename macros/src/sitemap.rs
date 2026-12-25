use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::quote;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{parse_quote, Expr, ExprLit, Ident, Item, ItemFn, Lit, Meta, Token};

pub struct Args {
    name: Option<String>,
    description: Option<String>,
    changefreq: Option<Ident>,
    priority: Option<Lit>,
    lastmod: Option<String>,
    exclude: bool,
    title: Option<String>,
    image: Option<String>,
    schema: Option<String>,
    noindex: bool,
}

pub fn expand(args: Args, input: TokenStream2) -> syn::Result<TokenStream2> {
    let items = parse_items(input)?;
    if items.len() == 1 {
        if let Item::Fn(function) = &items[0] {
            return expand_function(args, function);
        }
    }
    if let Some(name) = handler_struct_name(&items) {
        let docs = docs_of_items(&items);
        let registration = registration(&args, &name, docs)?;
        return Ok(quote! {
            #(#items)*
            #registration
        });
    }
    Err(syn::Error::new(
        Span::call_site(),
        "#[sitemap] must be placed above #[handler] on a free function",
    ))
}

fn expand_function(args: Args, function: &ItemFn) -> syn::Result<TokenStream2> {
    if !function.sig.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &function.sig.generics,
            "#[sitemap] does not support generic handlers",
        ));
    }
    if !has_handler_attribute(function) {
        return Err(syn::Error::new(
            function.sig.ident.span(),
            "place #[sitemap] directly above #[handler] or #[endpoint]",
        ));
    }
    let docs = doc_lines(&function.attrs);
    let registration = registration(&args, &function.sig.ident, docs)?;
    Ok(quote! {
        #function
        #registration
    })
}

fn registration(args: &Args, type_name: &Ident, docs: Option<String>) -> syn::Result<TokenStream2> {
    let host = host_crate()?;
    let name = args.name.clone().unwrap_or_else(|| type_name.to_string());
    if name.is_empty() {
        return Err(syn::Error::new(
            type_name.span(),
            "sitemap name cannot be empty",
        ));
    }
    let description = args.description.clone().or(docs);
    let description = match description {
        Some(text) if text.is_empty() => {
            return Err(syn::Error::new(
                type_name.span(),
                "sitemap description cannot be empty",
            ));
        }
        Some(text) => {
            let literal = syn::LitStr::new(&text, type_name.span());
            quote! { ::core::option::Option::Some(#literal) }
        }
        None => quote! { ::core::option::Option::None },
    };
    let changefreq = match &args.changefreq {
        Some(variant) => quote! { ::core::option::Option::Some(#host::ChangeFreq::#variant) },
        None => quote! { ::core::option::Option::None },
    };
    let priority = match &args.priority {
        Some(literal) => quote! { ::core::option::Option::Some(#literal as f32) },
        None => quote! { ::core::option::Option::None },
    };
    let lastmod = match &args.lastmod {
        Some(value) => {
            let literal = syn::LitStr::new(value, type_name.span());
            quote! { ::core::option::Option::Some(#literal) }
        }
        None => quote! { ::core::option::Option::None },
    };
    let exclude = args.exclude;
    let noindex = args.noindex;
    let optional = |value: &Option<String>| match value {
        Some(value) => {
            let literal = syn::LitStr::new(value, type_name.span());
            quote! { ::core::option::Option::Some(#literal) }
        }
        None => quote! { ::core::option::Option::None },
    };
    let title = optional(&args.title);
    let image = optional(&args.image);
    let schema = optional(&args.schema);
    let page = if args.title.is_some() || args.image.is_some() || args.schema.is_some() || noindex {
        quote! { .with_page(#title, #image, #schema, #noindex) }
    } else {
        quote! {}
    };
    let name = syn::LitStr::new(&name, type_name.span());
    Ok(quote! {
        const _: () = {
            #[allow(non_snake_case)]
            fn __sitemap_type_id() -> ::std::any::TypeId {
                ::std::any::TypeId::of::<#type_name>()
            }
            #[allow(non_snake_case)]
            fn __sitemap_type_name() -> &'static str {
                ::std::any::type_name::<#type_name>()
            }
            #host::inventory::submit! {
                #host::SitemapRecord::new(
                    __sitemap_type_id,
                    __sitemap_type_name,
                    #name,
                    #description,
                    #changefreq,
                    #priority,
                    #lastmod,
                    #exclude,
                )
                #page
            }
        };
    })
}

pub fn parse_args(args: TokenStream) -> syn::Result<Args> {
    let stream = TokenStream2::from(args);
    if stream.is_empty() {
        return Ok(empty_args());
    }
    let parser = Punctuated::<Meta, Token![,]>::parse_terminated;
    let metas = syn::parse::Parser::parse2(parser, stream)?;
    let mut parsed = empty_args();
    for meta in metas {
        apply_meta(&mut parsed, meta)?;
    }
    Ok(parsed)
}

fn empty_args() -> Args {
    Args {
        name: None,
        description: None,
        changefreq: None,
        priority: None,
        lastmod: None,
        exclude: false,
        title: None,
        image: None,
        schema: None,
        noindex: false,
    }
}

fn apply_meta(args: &mut Args, meta: Meta) -> syn::Result<()> {
    match meta {
        Meta::Path(path) if path.is_ident("exclude") => {
            if args.exclude {
                return Err(syn::Error::new(
                    path.span(),
                    "duplicate sitemap field `exclude`",
                ));
            }
            args.exclude = true;
            Ok(())
        }
        Meta::Path(path) if path.is_ident("noindex") => {
            if args.noindex {
                return Err(syn::Error::new(
                    path.span(),
                    "duplicate sitemap field `noindex`",
                ));
            }
            args.noindex = true;
            Ok(())
        }
        Meta::NameValue(name_value) => {
            let key = name_value
                .path
                .get_ident()
                .ok_or_else(|| {
                    syn::Error::new(name_value.path.span(), "sitemap fields must be bare names")
                })?
                .to_string();
            match key.as_str() {
                "name" => set_once(&mut args.name, name_value.path.span(), "name", || {
                    expr_string(&name_value.value)
                })?,
                "description" => {
                    set_once(
                        &mut args.description,
                        name_value.path.span(),
                        "description",
                        || string_literal(&name_value.value, "description"),
                    )?;
                }
                "changefreq" => {
                    let value = expr_string(&name_value.value)?;
                    let variant = changefreq_variant(&value).ok_or_else(|| {
                        syn::Error::new(
                            name_value.value.span(),
                            "changefreq must be always, hourly, daily, weekly, monthly, yearly, or never",
                        )
                    })?;
                    if args.changefreq.is_some() {
                        return Err(syn::Error::new(
                            name_value.path.span(),
                            "duplicate sitemap field `changefreq`",
                        ));
                    }
                    args.changefreq = Some(Ident::new(variant, name_value.value.span()));
                }
                "priority" => {
                    let literal = priority_literal(&name_value.value)?;
                    if args.priority.is_some() {
                        return Err(syn::Error::new(
                            name_value.path.span(),
                            "duplicate sitemap field `priority`",
                        ));
                    }
                    args.priority = Some(literal);
                }
                "lastmod" => {
                    let value = string_literal(&name_value.value, "lastmod")?;
                    if !is_w3c_datetime(&value) {
                        return Err(syn::Error::new(
                            name_value.value.span(),
                            "lastmod must be YYYY-MM-DD or a W3C datetime, for example 2026-12-06T18:04Z",
                        ));
                    }
                    set_string(&mut args.lastmod, name_value.path.span(), "lastmod", value)?;
                }
                "title" => {
                    let value = string_literal(&name_value.value, "title")?;
                    set_string(&mut args.title, name_value.path.span(), "title", value)?;
                }
                "image" => {
                    let value = string_literal(&name_value.value, "image")?;
                    set_string(&mut args.image, name_value.path.span(), "image", value)?;
                }
                "schema" => {
                    let value = string_literal(&name_value.value, "schema")?;
                    set_string(&mut args.schema, name_value.path.span(), "schema", value)?;
                }
                "noindex" => {
                    args.noindex = bool_literal(&name_value.value)?;
                }
                "exclude" => {
                    let value = bool_literal(&name_value.value)?;
                    if args.exclude && value {
                        return Err(syn::Error::new(
                            name_value.path.span(),
                            "duplicate sitemap field `exclude`",
                        ));
                    }
                    args.exclude = value;
                }
                other => {
                    return Err(syn::Error::new(
                        name_value.path.span(),
                        format!(
                            "unknown sitemap field `{other}`; expected name, description, changefreq, priority, lastmod, exclude, title, image, schema, or noindex"
                        ),
                    ));
                }
            }
            Ok(())
        }
        other => Err(syn::Error::new(
            other.span(),
            "sitemap fields are written as `name = \"value\"`",
        )),
    }
}

fn set_once(
    slot: &mut Option<String>,
    span: Span,
    field: &str,
    value: impl FnOnce() -> syn::Result<String>,
) -> syn::Result<()> {
    let value = value()?;
    set_string(slot, span, field, value)
}

fn set_string(
    slot: &mut Option<String>,
    span: Span,
    field: &str,
    value: String,
) -> syn::Result<()> {
    if value.is_empty() {
        return Err(syn::Error::new(
            span,
            format!("sitemap {field} cannot be empty"),
        ));
    }
    if slot.is_some() {
        return Err(syn::Error::new(
            span,
            format!("duplicate sitemap field `{field}`"),
        ));
    }
    *slot = Some(value);
    Ok(())
}

fn expr_string(expr: &Expr) -> syn::Result<String> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(literal),
            ..
        }) => Ok(literal.value()),
        Expr::Path(path) => path
            .path
            .get_ident()
            .map(ToString::to_string)
            .ok_or_else(|| syn::Error::new(expr.span(), "expected an identifier or a string")),
        _ => Err(syn::Error::new(
            expr.span(),
            "expected a string literal or an identifier",
        )),
    }
}

fn string_literal(expr: &Expr, field: &str) -> syn::Result<String> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Str(literal),
            ..
        }) => Ok(literal.value()),
        _ => Err(syn::Error::new(
            expr.span(),
            format!("{field} must be a string literal"),
        )),
    }
}

fn bool_literal(expr: &Expr) -> syn::Result<bool> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Bool(literal),
            ..
        }) => Ok(literal.value()),
        _ => Err(syn::Error::new(
            expr.span(),
            "exclude must be true or false",
        )),
    }
}

fn priority_literal(expr: &Expr) -> syn::Result<Lit> {
    let literal = match expr {
        Expr::Lit(ExprLit {
            lit: literal @ (Lit::Float(_) | Lit::Int(_)),
            ..
        }) => literal.clone(),
        _ => {
            return Err(syn::Error::new(
                expr.span(),
                "priority must be a number from 0.0 to 1.0",
            ));
        }
    };
    let value: f64 = match &literal {
        Lit::Float(literal) => literal.base10_parse()?,
        Lit::Int(literal) => literal.base10_parse()?,
        _ => unreachable!("priority literal is a float or an int"),
    };
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(syn::Error::new(
            expr.span(),
            "priority must be a number from 0.0 to 1.0",
        ));
    }
    Ok(literal)
}

fn changefreq_variant(value: &str) -> Option<&'static str> {
    Some(match value.trim().to_ascii_lowercase().as_str() {
        "always" => "Always",
        "hourly" => "Hourly",
        "daily" => "Daily",
        "weekly" => "Weekly",
        "monthly" => "Monthly",
        "yearly" => "Yearly",
        "never" => "Never",
        _ => return None,
    })
}

fn has_handler_attribute(function: &ItemFn) -> bool {
    function.attrs.iter().any(|attribute| {
        attribute.path().segments.last().is_some_and(|segment| {
            matches!(segment.ident.to_string().as_str(), "handler" | "endpoint")
        })
    })
}

fn handler_struct_name(items: &[Item]) -> Option<Ident> {
    items.iter().find_map(|item| match item {
        Item::Struct(item) => Some(item.ident.clone()),
        _ => None,
    })
}

fn docs_of_items(items: &[Item]) -> Option<String> {
    items.iter().find_map(|item| match item {
        Item::Struct(item) => doc_lines(&item.attrs),
        Item::Fn(item) => doc_lines(&item.attrs),
        _ => None,
    })
}

fn doc_lines(attrs: &[syn::Attribute]) -> Option<String> {
    let mut lines = Vec::new();
    for attribute in attrs {
        if !attribute.path().is_ident("doc") {
            continue;
        }
        let Ok(name_value) = attribute.meta.require_name_value() else {
            continue;
        };
        if let Expr::Lit(ExprLit {
            lit: Lit::Str(literal),
            ..
        }) = &name_value.value
        {
            let line = literal.value().trim().to_owned();
            if !line.is_empty() {
                lines.push(line);
            }
        }
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join(" "))
    }
}

fn parse_items(input: TokenStream2) -> syn::Result<Vec<Item>> {
    struct Many(Vec<Item>);
    impl syn::parse::Parse for Many {
        fn parse(input: syn::parse::ParseStream<'_>) -> syn::Result<Self> {
            let mut items = Vec::new();
            while !input.is_empty() {
                items.push(input.parse()?);
            }
            Ok(Self(items))
        }
    }
    Ok(syn::parse2::<Many>(input)?.0)
}

fn host_crate() -> syn::Result<syn::Path> {
    // Rustdoc compiles examples as a crate with the library's own name, so
    // proc-macro-crate reports `Itself` even though `crate::` is the doctest.
    // `::sawe::sitemap` is the dependency name for real users and that doctest.
    // Inside this crate, `extern crate self as sawe::sitemap` makes the same
    // path resolve.
    match proc_macro_crate::crate_name("sawe::sitemap") {
        Ok(proc_macro_crate::FoundCrate::Name(name)) => {
            let ident = Ident::new(&name, Span::call_site());
            Ok(parse_quote!(::#ident))
        }
        Ok(proc_macro_crate::FoundCrate::Itself) | Err(_) => Ok(parse_quote!(::sawe::sitemap)),
    }
}

/// Keep the macro's datetime check aligned with `sawe::sitemap::is_w3c_datetime`.
fn is_w3c_datetime(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 10 || !is_date(&bytes[..10]) {
        return false;
    }
    if bytes.len() == 10 {
        return true;
    }
    if bytes.get(10) != Some(&b'T') || bytes.len() < 16 || !is_hhmm(&bytes[11..16]) {
        return false;
    }
    let mut index = 16;
    if bytes.get(index) == Some(&b':') {
        if bytes.len() < index + 3 || !is_two_digits(&bytes[index + 1..index + 3]) {
            return false;
        }
        index += 3;
        if bytes.get(index) == Some(&b'.') {
            index += 1;
            let start = index;
            while bytes.get(index).is_some_and(u8::is_ascii_digit) {
                index += 1;
            }
            if index == start {
                return false;
            }
        }
    }
    if bytes[index..] == *b"Z" {
        return true;
    }
    bytes.len() == index + 6 && matches!(bytes[index], b'+' | b'-') && is_hhmm(&bytes[index + 1..])
}

fn is_date(bytes: &[u8]) -> bool {
    bytes.len() == 10
        && is_two_digits(&bytes[0..2])
        && is_two_digits(&bytes[2..4])
        && bytes[4] == b'-'
        && matches!(&bytes[5..7], [b'0', b'1'..=b'9'] | [b'1', b'0'..=b'2'])
        && bytes[7] == b'-'
        && matches!(
            &bytes[8..10],
            [b'0', b'1'..=b'9'] | [b'1'..=b'2', b'0'..=b'9'] | [b'3', b'0'..=b'1']
        )
}

fn is_hhmm(bytes: &[u8]) -> bool {
    bytes.len() == 5
        && matches!(
            &bytes[0..2],
            [b'0'..=b'1', b'0'..=b'9'] | [b'2', b'0'..=b'3']
        )
        && bytes[2] == b':'
        && matches!(&bytes[3..5], [b'0'..=b'5', b'0'..=b'9'])
}

fn is_two_digits(bytes: &[u8]) -> bool {
    bytes.iter().all(u8::is_ascii_digit)
}

#[cfg(test)]
mod tests {
    use super::is_w3c_datetime;

    #[test]
    fn datetime_matches_the_runtime_rules() {
        assert!(is_w3c_datetime("2026-12-06"));
        assert!(is_w3c_datetime("2026-12-06T18:04:05.12+02:00"));
        assert!(!is_w3c_datetime("2026-12-06T18:04"));
        assert!(!is_w3c_datetime("2026-13-01"));
    }
}
