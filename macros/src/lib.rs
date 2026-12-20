mod sitemap;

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