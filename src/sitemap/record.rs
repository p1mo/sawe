use std::any::TypeId;

use crate::ChangeFreq;

/// Compile-time metadata registered by [`crate::sitemap`].
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct SitemapRecord {
    /// Concrete handler type produced by `#[handler]`.
    pub type_id: fn() -> TypeId,
    /// Full rustc type path, used to tell same-named handlers apart.
    pub type_name: fn() -> &'static str,
    /// User name, or the function name when `name` is omitted.
    pub name: &'static str,
    /// Human description from the attribute or doc comments.
    pub description: Option<&'static str>,
    /// Protocol change frequency.
    pub changefreq: Option<ChangeFreq>,
    /// Protocol priority. The macro only emits an in-range finite value.
    pub priority: Option<f32>,
    /// Protocol last modification time.
    pub lastmod: Option<&'static str>,
    /// When set, discovery skips this handler.
    pub exclude: bool,
}

impl SitemapRecord {
    #[doc(hidden)]
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        type_id: fn() -> TypeId,
        type_name: fn() -> &'static str,
        name: &'static str,
        description: Option<&'static str>,
        changefreq: Option<ChangeFreq>,
        priority: Option<f32>,
        lastmod: Option<&'static str>,
        exclude: bool,
    ) -> Self {
        Self {
            type_id,
            type_name,
            name,
            description,
            changefreq,
            priority,
            lastmod,
            exclude,
        }
    }
}

inventory::collect!(SitemapRecord);

pub(crate) fn records() -> Vec<&'static SitemapRecord> {
    inventory::iter::<SitemapRecord>.into_iter().collect()
}
