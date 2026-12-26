//! Fills [`PageMeta`] from the router and `#[sitemap(..)]` on every request.
//!
//! ```ignore
//! #[sitemap(title = "Blog post", schema = "BlogPosting")]
//! #[handler]
//! async fn post(req: &mut Request, depot: &mut Depot) -> Result<Text<String>, sawe::Error> {
//!     let mut page = depot.page_meta()?;
//!     page.title(load_title(req)); // only what the route can not know
//!     Ok(Text::Html(format!("<head>{}</head>", page.head()?)))
//! }
//!
//! let router = Router::with_path("blog/{slug}").get(post).seo(site);
//! ```

use std::collections::HashMap;
use std::sync::Arc;

use salvo::prelude::{Depot, FlowCtrl, Handler, Request, Response, Router, async_trait};

use super::{humanize, PageMeta, SiteMeta};
use crate::sitemap::{page_records, SitemapRecord};
use crate::{InjectDepotExt, InjectError};


/// Hoop that puts the [`PageMeta`] of the matched route into the depot.
pub struct SeoMeta {
    site: Arc<SiteMeta>,
    routes: HashMap<String, Option<&'static SitemapRecord>>,
}

impl SeoMeta {

    /// Read the routes of `router`. Routes added later only get the base meta.
    pub fn new(site: SiteMeta, router: &Router) -> Self {
        let mut routes = HashMap::new();
        for (pattern, record) in page_records(router) {
            routes.entry(route_key(&pattern)).or_insert(record);
        }
        Self { site: Arc::new(site), routes }
    }

    /// The meta of `path` that was matched by the route `pattern`.
    fn page(&self, path: &str, pattern: &str) -> PageMeta {
        let mut page = PageMeta::new(self.site.clone(), path);

        if let Some(Some(record)) = self.routes.get(&route_key(pattern)) {
            if let Some(title) = record.title {
                page.title(title);
            }
            if let Some(description) = record.description {
                page.description(description);
            }
            if let Some(image) = record.image {
                page.image(image);
            }
            if let Some(schema) = record.schema {
                page.schema(schema);
            }
            if let Some(lastmod) = record.lastmod {
                page.modified(lastmod);
            }
            if record.noindex {
                page.noindex();
            }
        }

        // only link parents that are routes themselves
        let segments: Vec<&str> = path.split('/').filter(|segment| !segment.is_empty()).collect();
        if segments.is_empty() {
            return page;
        }
        let pattern_segments: Vec<&str> = pattern.split('/').filter(|segment| !segment.is_empty()).collect();
        let mut crumbs = vec![(self.site_name(), "/".to_string())];
        for length in 1..segments.len().min(pattern_segments.len()) {
            if let Some(record) = self.routes.get(&route_key(&pattern_segments[..length].join("/"))) {
                let name = record.and_then(|record| record.title).map(str::to_string).unwrap_or_else(|| humanize(segments[length - 1]));
                crumbs.push((name, segments[..length].join("/")));
            }
        }
        page.breadcrumbs(crumbs);
        page
    }

    fn site_name(&self) -> String {
        self.site.name().to_string()
    }

}

/// `"/posts/{id|\d{4}}/"` and `"posts/{id}"` are the same route.
fn route_key(pattern: &str) -> String {
    let mut key = String::new();
    let mut depth = 0usize;
    for character in pattern.trim_matches('/').chars() {
        match character {
            '{' => {
                if depth == 0 {
                    key.push_str("{}");
                }
                depth += 1;
            }
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => key.push(character),
            _ => {}
        }
    }
    key
}

#[async_trait]
impl Handler for SeoMeta {
    async fn handle(
        &self,
        req: &mut Request,
        depot: &mut Depot,
        _res: &mut Response,
        _ctrl: &mut FlowCtrl,
    ) {
        depot.insert_typed(self.page(req.uri().path(), req.matched_path()));
    }
}


/// `router.seo(site)`: automatic meta for every route of the router.
pub trait RouterSeoExt: Sized {
    fn seo(self, site: SiteMeta) -> Self;
}

impl RouterSeoExt for Router {
    fn seo(self, site: SiteMeta) -> Self {
        let meta = SeoMeta::new(site, &self);
        self.hoop(meta)
    }
}


/// The [`PageMeta`] of the current request.
pub trait SeoDepotExt {
    /// A copy to change and render, or [`InjectError::NotInjected`] without [`RouterSeoExt::seo`].
    fn page_meta(&self) -> Result<PageMeta, InjectError>;
}

impl SeoDepotExt for Depot {
    fn page_meta(&self) -> Result<PageMeta, InjectError> {
        self.extension::<PageMeta>().cloned()
    }
}
