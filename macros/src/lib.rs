mod embed;
mod sitemap;

/// Embeds a directory into the binary.
///
/// The path always comes first; the options after it may be given in any order.
///
/// | position | option                         | meaning                                       | default  |
/// |----------|--------------------------------|-----------------------------------------------|----------|
/// | first    | `"assets"` (string literal)    | directory, relative to `CARGO_MANIFEST_DIR`   | required |
/// | any      | `true` / `false`               | keep the directory name as path prefix        | `false`  |
/// | any      | `Compression::X` (or just `X`) | `None`, `Fast`, `Balanced`, `Best`, `Maximum` | `None`   |
///
/// ```ignore
/// embed_dir!("assets");
/// embed_dir!("assets", true);
/// embed_dir!("assets", Compression::Balanced, true);
/// embed_dir!("assets", true, Compression::Best);
/// ```
#[proc_macro]
pub fn embed_dir(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    embed::expand(input.into())
        .unwrap_or_else(|message| {
            let message = format!("embed_dir!: {message}");
            quote::quote!(::core::compile_error!(#message))
        })
        .into()
}

/// Register sitemap metadata for the handler below this attribute.
///
/// The attribute must sit directly above `#[handler]` or `#[endpoint]`.
#[proc_macro_attribute]
pub fn sitemap(args: proc_macro::TokenStream, input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let args = match sitemap::parse_args(args) {
        Ok(args) => args,
        Err(error) => return error.to_compile_error().into(),
    };
    let input = syn::parse_macro_input!(input as proc_macro2::TokenStream);
    match sitemap::expand(args, input) {
        Ok(stream) => stream.into(),
        Err(error) => error.to_compile_error().into(),
    }
}