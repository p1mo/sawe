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
    /// Page title for the meta tags.
    pub title: Option<&'static str>,
    /// Share image for the meta tags.
    pub image: Option<&'static str>,
    /// Schema.org type of the page.
    pub schema: Option<&'static str>,
    /// Keep the page out of search results and the sitemap.
    pub noindex: bool,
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
            title: None,
            image: None,
            schema: None,
            noindex: false,
        }
    }

    /// Fields that only the meta tags use.
    #[doc(hidden)]
    #[must_use]
    pub const fn with_page(
        mut self,
        title: Option<&'static str>,
        image: Option<&'static str>,
        schema: Option<&'static str>,
        noindex: bool,
    ) -> Self {
        self.title = title;
        self.image = image;
        self.schema = schema;
        self.noindex = noindex;
        self
    }
}

inventory::collect!(SitemapRecord);

pub(crate) fn records() -> Vec<&'static SitemapRecord> {
    inventory::iter::<SitemapRecord>.into_iter().collect()
}
