use std::collections::BTreeMap;
use std::fmt;

use salvo::routing::Router;
use url::Url;

use super::discover::{discover, normalize_path, route_from_meta, FoundRoute, Registry};
use super::xml::{comment_text, escape_xml};
use super::{is_w3c_datetime, ChangeFreq, Priority, SitemapError};

/// One `<url>` entry.
#[derive(Debug, Clone, PartialEq)]
pub struct SitemapUrl {
    path: String,
    name: Option<String>,
    description: Option<String>,
    lastmod: Option<String>,
    changefreq: Option<ChangeFreq>,
    priority: Option<Priority>,
}

impl SitemapUrl {
    pub(crate) fn from_found(route: FoundRoute) -> Self {
        Self {
            path: route.path,
            name: route.name,
            description: route.description,
            lastmod: route.lastmod,
            changefreq: route.changefreq,
            priority: route.priority,
        }
    }

    /// Route path, always beginning with `/`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Name from `#[sitemap(name = "...")]`, when the handler had one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Description from the attribute or the handler's doc comments.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// `<lastmod>` value.
    #[must_use]
    pub fn lastmod(&self) -> Option<&str> {
        self.lastmod.as_deref()
    }

    /// `<changefreq>` value.
    #[must_use]
    pub const fn changefreq(&self) -> Option<ChangeFreq> {
        self.changefreq
    }

    /// `<priority>` value.
    #[must_use]
    pub fn priority(&self) -> Option<f32> {
        self.priority.map(Priority::get)
    }

    /// Set the label used by [`Sitemap::by_name`].
    pub fn set_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.name = Some(name.into());
        self
    }

    /// Set the description written into the XML as a comment.
    ///
    /// The sitemap protocol has no description element. A comment keeps the
    /// document valid for crawlers and still visible to people reading the file.
    pub fn set_description(&mut self, description: impl Into<String>) -> &mut Self {
        self.description = Some(description.into());
        self
    }

    /// Set `<changefreq>`.
    pub const fn set_changefreq(&mut self, changefreq: ChangeFreq) -> &mut Self {
        self.changefreq = Some(changefreq);
        self
    }

    /// Set `<priority>`.
    ///
    /// # Errors
    ///
    /// Returns [`SitemapError::Priority`] when `priority` is outside `0.0..=1.0`.
    pub fn set_priority(&mut self, priority: f32) -> Result<&mut Self, SitemapError> {
        self.priority = Some(Priority::new(priority)?);
        Ok(self)
    }

    /// Set `<lastmod>`.
    ///
    /// # Errors
    ///
    /// Returns [`SitemapError::LastMod`] when `lastmod` is not `YYYY-MM-DD` or a W3C datetime.
    pub fn set_lastmod(&mut self, lastmod: impl Into<String>) -> Result<&mut Self, SitemapError> {
        let lastmod = lastmod.into();
        if !is_w3c_datetime(&lastmod) {
            return Err(SitemapError::LastMod { value: lastmod });
        }
        self.lastmod = Some(lastmod);
        Ok(self)
    }
}

/// A sitemap document produced from a router, plus any URLs added by hand.
#[derive(Debug, Clone)]
pub struct Sitemap {
    base_url: Url,
    urls: BTreeMap<String, SitemapUrl>,
    registry: Registry,
}

impl Sitemap {
    pub(crate) fn from_router(router: &Router, base_url: &str) -> Result<Self, SitemapError> {
        let base_url = parse_base(base_url)?;
        let urls = discover(router)
            .into_iter()
            .map(|(path, route)| (path, SitemapUrl::from_found(route)))
            .collect();
        Ok(Self {
            base_url,
            urls,
            registry: Registry::load(),
        })
    }

    /// Number of URLs in the document.
    #[must_use]
    pub fn len(&self) -> usize {
        self.urls.len()
    }

    /// Whether discovery and manual inserts produced nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.urls.is_empty()
    }

    /// URLs in path order.
    pub fn urls(&self) -> impl Iterator<Item = &SitemapUrl> {
        self.urls.values()
    }

    /// The entry whose path normalizes to `path`.
    #[must_use]
    pub fn by_path(&self, path: &str) -> Option<&SitemapUrl> {
        self.urls.get(&normalize_path(path))
    }

    /// The entry registered under `name`.
    ///
    /// Two concrete paths can share a handler name. This returns the first in
    /// path order. Use [`Self::iter_named`] to see all of them.
    #[must_use]
    pub fn by_name(&self, name: &str) -> Option<&SitemapUrl> {
        self.urls.values().find(|url| url.name() == Some(name))
    }

    /// Every URL whose handler was named `name`.
    pub fn iter_named<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a SitemapUrl> + 'a {
        let name = name.to_owned();
        self.urls
            .values()
            .filter(move |url| url.name() == Some(name.as_str()))
    }

    /// Insert or reuse a concrete path.
    ///
    /// Database-backed pages (a blog post, a writer id) belong here. Parameter
    /// patterns such as `/writers/{id}` are never discovered on their own.
    pub fn add_path(&mut self, path: impl AsRef<str>) -> &mut SitemapUrl {
        let path = normalize_path(path.as_ref());
        self.urls
            .entry(path.clone())
            .or_insert_with(|| SitemapUrl::from_found(empty_route(path)))
    }

    /// Insert `path` using the metadata of a `#[sitemap(name = "...")]` handler.
    ///
    /// # Errors
    ///
    /// Returns [`SitemapError::UnknownName`] or [`SitemapError::AmbiguousName`].
    pub fn add_named(
        &mut self,
        path: impl AsRef<str>,
        name: &str,
    ) -> Result<&mut SitemapUrl, SitemapError> {
        let record = self.registry.by_name(name)?;
        let path = normalize_path(path.as_ref());
        let route = route_from_meta(path.clone(), Some(record));
        Ok(self
            .urls
            .entry(path)
            .or_insert_with(|| SitemapUrl::from_found(route)))
    }

    /// Sitemap XML. Identical to [`ToString::to_string`].
    #[must_use]
    pub fn to_xml(&self) -> String {
        let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        xml.push_str("<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        for url in self.urls.values() {
            xml.push_str("  <url>\n");
            if let Some(description) = url.description() {
                xml.push_str("    <!-- ");
                xml.push_str(&comment_text(description));
                xml.push_str(" -->\n");
            }
            xml.push_str("    <loc>");
            xml.push_str(&escape_xml(&self.absolute_url(url.path())));
            xml.push_str("</loc>\n");
            if let Some(lastmod) = url.lastmod() {
                xml.push_str("    <lastmod>");
                xml.push_str(&escape_xml(lastmod));
                xml.push_str("</lastmod>\n");
            }
            if let Some(changefreq) = url.changefreq() {
                xml.push_str("    <changefreq>");
                xml.push_str(changefreq.as_str());
                xml.push_str("</changefreq>\n");
            }
            if let Some(priority) = url.priority {
                xml.push_str("    <priority>");
                xml.push_str(&priority.format());
                xml.push_str("</priority>\n");
            }
            xml.push_str("  </url>\n");
        }
        xml.push_str("</urlset>\n");
        xml
    }

    /// Alias of [`Self::to_xml`] kept for the path-only builder.
    #[must_use]
    pub fn render(&self) -> String {
        self.to_xml()
    }

    fn absolute_url(&self, path: &str) -> String {
        let mut url = self.base_url.clone();
        let prefix = url.path().trim_end_matches('/');
        let route = path.trim_matches('/');
        let full_path = if route.is_empty() {
            if prefix.is_empty() {
                "/".to_owned()
            } else {
                format!("{prefix}/")
            }
        } else if prefix.is_empty() {
            format!("/{route}")
        } else {
            format!("{prefix}/{route}")
        };
        url.set_path(&full_path);
        url.set_query(None);
        url.set_fragment(None);
        url.to_string()
    }
}

impl fmt::Display for Sitemap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_xml())
    }
}

fn empty_route(path: String) -> FoundRoute {
    FoundRoute {
        path,
        name: None,
        description: None,
        changefreq: None,
        priority: None,
        lastmod: None,
    }
}

pub(crate) fn parse_base(base_url: &str) -> Result<Url, SitemapError> {
    let mut base_url = Url::parse(base_url)?;
    base_url.set_query(None);
    base_url.set_fragment(None);
    Ok(base_url)
}

/// Build a sitemap from a Salvo router.
pub trait RouterSitemap {
    /// Discover static GET routes and attach `#[sitemap]` metadata.
    ///
    /// `base_url` is the origin used for every `<loc>`. Query strings and
    /// fragments are removed. A path prefix on the base, such as
    /// `https://example.com/app`, is preserved.
    ///
    /// Routes with `{param}` or `*` are omitted: a sitemap needs a concrete
    /// URL. Add those with [`Sitemap::add_named`] or [`Sitemap::add_path`].
    /// Handlers marked `#[sitemap(exclude)]` are omitted too. Non-GET method
    /// filters, and host/scheme/port filters, are omitted because they are not
    /// a single canonical URL.
    ///
    /// # Errors
    ///
    /// Returns [`SitemapError::BaseUrl`] when `base_url` is not absolute.
    fn sitemap(&self, base_url: &str) -> Result<Sitemap, SitemapError>;
}

impl RouterSitemap for Router {
    fn sitemap(&self, base_url: &str) -> Result<Sitemap, SitemapError> {
        Sitemap::from_router(self, base_url)
    }
}
