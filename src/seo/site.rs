//! Meta tags and JSON-LD built from one base.
//!
//! Set the site up once with [`SiteMeta`], then every page starts from it as a
//! [`PageMeta`]. With the `sitemap` feature the pages are filled from
//! `#[sitemap(..)]` automatically, see `RouterSeoExt::seo`.
//!
//! ```ignore
//! let mut site = SiteMeta::new("https://example.com", "Example");
//! site.description("What the site is about")
//!     .image("/og.png")
//!     .logo("/logo.png");
//!
//! let mut page = site.page("/pricing");
//! page.title("Pricing").schema("Product");
//! let head = page.head()?; // everything for <head>
//! ```

use std::sync::Arc;

use serde_json::{json, Value};

use super::{escape_html, GraphEntity, SeoError, TypeDirectory};


/// # The base meta of a website, set once at start
#[derive(Debug, Clone)]
pub struct SiteMeta {
    base_url: String,
    name: String,
    title_template: String,
    description: Option<String>,
    locale: String,
    image: Option<String>,
    image_alt: Option<String>,
    theme_color: Option<String>,
    author: Option<String>,
    robots: String,
    twitter_site: Option<String>,
    icon: Option<(String, String)>,
    apple_touch_icon: Option<String>,
    manifest: Option<String>,
    logo: Option<String>,
    same_as: Vec<String>,
    bing_token: Option<String>,
    google_token: Option<String>,
}

impl SiteMeta {

    /// `base_url` is the public origin (`https://example.com`), `name` the site name.
    ///
    /// The request's `Host` header is never used for links.
    pub fn new(base_url: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            name: name.into(),
            title_template: "{title} | {site}".to_string(),
            description: None,
            locale: "en_US".to_string(),
            image: None,
            image_alt: None,
            theme_color: None,
            author: None,
            robots: "index, follow".to_string(),
            twitter_site: None,
            icon: None,
            apple_touch_icon: None,
            manifest: None,
            logo: None,
            same_as: Vec::new(),
            bing_token: None,
            google_token: None,
        }
    }

    /// #### `<title>` of every page, `{title}` and `{site}` are replaced (default `{title} | {site}`)
    pub fn title_template(&mut self, template: impl Into<String>) -> &mut Self {
        self.title_template = template.into();
        self
    }

    /// #### description of pages that have none
    pub fn description(&mut self, description: impl Into<String>) -> &mut Self {
        self.description = Some(description.into());
        self
    }

    /// #### like `en_US` (default) or `de_DE`
    pub fn locale(&mut self, locale: impl Into<String>) -> &mut Self {
        self.locale = locale.into();
        self
    }

    /// #### share image of pages that have none, a full url or a path below `base_url`
    pub fn image(&mut self, image: impl Into<String>) -> &mut Self {
        self.image = Some(image.into());
        self
    }

    pub fn image_alt(&mut self, alt: impl Into<String>) -> &mut Self {
        self.image_alt = Some(alt.into());
        self
    }

    pub fn theme_color(&mut self, color: impl Into<String>) -> &mut Self {
        self.theme_color = Some(color.into());
        self
    }

    pub fn author(&mut self, author: impl Into<String>) -> &mut Self {
        self.author = Some(author.into());
        self
    }

    /// #### default `index, follow`
    pub fn robots(&mut self, robots: impl Into<String>) -> &mut Self {
        self.robots = robots.into();
        self
    }

    /// #### `@account` of the site for twitter cards
    pub fn twitter_site(&mut self, account: impl Into<String>) -> &mut Self {
        self.twitter_site = Some(account.into());
        self
    }

    pub fn icon(&mut self, mime: impl Into<String>, href: impl Into<String>) -> &mut Self {
        self.icon = Some((mime.into(), href.into()));
        self
    }

    pub fn apple_touch_icon(&mut self, href: impl Into<String>) -> &mut Self {
        self.apple_touch_icon = Some(href.into());
        self
    }

    pub fn manifest(&mut self, href: impl Into<String>) -> &mut Self {
        self.manifest = Some(href.into());
        self
    }

    /// #### logo of the organization in the JSON-LD
    pub fn logo(&mut self, logo: impl Into<String>) -> &mut Self {
        self.logo = Some(logo.into());
        self
    }

    /// #### a profile of the organization elsewhere, can be called more than once
    pub fn same_as(&mut self, url: impl Into<String>) -> &mut Self {
        self.same_as.push(url.into());
        self
    }

    pub fn bing_verification(&mut self, token: impl Into<String>) -> &mut Self {
        self.bing_token = Some(token.into());
        self
    }

    pub fn google_verification(&mut self, token: impl Into<String>) -> &mut Self {
        self.google_token = Some(token.into());
        self
    }

    /// The site name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A full url for `path`. Full urls are returned unchanged.
    pub fn url(&self, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") || path.starts_with("//") {
            return path.to_string();
        }
        let path = path.split(['?', '#']).next().unwrap_or_default().trim_matches('/');
        format!("{}/{}", self.base_url, path)
    }

    /// Start the meta of the page at `path` from this base.
    pub fn page(&self, path: &str) -> PageMeta {
        PageMeta::new(Arc::new(self.clone()), path)
    }

}


/// # Meta of one page
///
/// Everything that is not set here comes from [`SiteMeta`].
#[derive(Debug, Clone)]
pub struct PageMeta {
    site: Arc<SiteMeta>,
    path: String,
    canonical: Option<String>,
    title: Option<String>,
    description: Option<String>,
    image: Option<String>,
    image_alt: Option<String>,
    schema: String,
    robots: Option<String>,
    author: Option<String>,
    published: Option<String>,
    modified: Option<String>,
    breadcrumbs: Vec<(String, String)>,
    entities: Vec<GraphEntity>,
}

impl PageMeta {

    pub(crate) fn new(site: Arc<SiteMeta>, path: &str) -> Self {
        let path = format!("/{}", path.split(['?', '#']).next().unwrap_or_default().trim_matches('/'));
        let breadcrumbs = match path.as_str() {
            "/" => Vec::new(),
            _ => vec![(site.name.clone(), site.url("/"))],
        };
        Self {
            site,
            path,
            canonical: None,
            title: None,
            description: None,
            image: None,
            image_alt: None,
            schema: "WebPage".to_string(),
            robots: None,
            author: None,
            published: None,
            modified: None,
            breadcrumbs,
            entities: Vec::new(),
        }
    }

    pub fn title(&mut self, title: impl Into<String>) -> &mut Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(&mut self, description: impl Into<String>) -> &mut Self {
        self.description = Some(description.into());
        self
    }

    pub fn image(&mut self, image: impl Into<String>) -> &mut Self {
        self.image = Some(image.into());
        self
    }

    pub fn image_alt(&mut self, alt: impl Into<String>) -> &mut Self {
        self.image_alt = Some(alt.into());
        self
    }

    /// #### Schema.org type of the page (default `WebPage`)
    ///
    /// `Article`, `NewsArticle` and `BlogPosting` also get the article tags.
    pub fn schema(&mut self, schema: impl Into<String>) -> &mut Self {
        self.schema = schema.into();
        self
    }

    pub fn robots(&mut self, robots: impl Into<String>) -> &mut Self {
        self.robots = Some(robots.into());
        self
    }

    /// #### keep this page out of search results
    pub fn noindex(&mut self) -> &mut Self {
        self.robots("noindex, follow")
    }

    pub fn author(&mut self, author: impl Into<String>) -> &mut Self {
        self.author = Some(author.into());
        self
    }

    /// #### `YYYY-MM-DD` or a W3C datetime
    pub fn published(&mut self, date: impl Into<String>) -> &mut Self {
        self.published = Some(date.into());
        self
    }

    pub fn modified(&mut self, date: impl Into<String>) -> &mut Self {
        self.modified = Some(date.into());
        self
    }

    /// #### another canonical url than `base_url` + path
    pub fn canonical(&mut self, url: impl Into<String>) -> &mut Self {
        self.canonical = Some(url.into());
        self
    }

    /// #### replace the automatic breadcrumbs above this page, `(name, path)`
    ///
    /// The page itself is added at the end.
    pub fn breadcrumbs<N, P>(&mut self, crumbs: impl IntoIterator<Item = (N, P)>) -> &mut Self
    where
        N: Into<String>,
        P: AsRef<str>,
    {
        self.breadcrumbs = crumbs.into_iter().map(|(name, path)| (name.into(), self.site.url(path.as_ref()))).collect();
        self
    }

    /// #### add your own JSON-LD node (a product, an event, ...)
    pub fn entity(&mut self, entity: GraphEntity) -> &mut Self {
        self.entities.push(entity);
        self
    }

    pub fn canonical_url(&self) -> String {
        match &self.canonical {
            Some(url) => self.site.url(url),
            None => self.site.url(&self.path),
        }
    }

    /// The title without the site template.
    fn short_title(&self) -> String {
        match &self.title {
            Some(title) => title.clone(),
            None => match self.path.rsplit('/').next().filter(|segment| !segment.is_empty()) {
                Some(segment) => humanize(segment),
                None => self.site.name.clone(),
            },
        }
    }

    /// The text of `<title>`.
    pub fn full_title(&self) -> String {
        let title = self.short_title();
        if title == self.site.name {
            return title;
        }
        self.site.title_template.replace("{site}", &self.site.name).replace("{title}", &title)
    }

    fn summary(&self) -> Option<String> {
        self.description
            .as_ref()
            .or(self.site.description.as_ref())
            .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|text| !text.is_empty())
    }

    fn share_image(&self) -> Option<(String, Option<&String>)> {
        match (&self.image, &self.site.image) {
            (Some(image), _) => Some((self.site.url(image), self.image_alt.as_ref())),
            (None, Some(image)) => Some((self.site.url(image), self.site.image_alt.as_ref())),
            (None, None) => None,
        }
    }

    fn is_article(&self) -> bool {
        matches!(self.schema.as_str(), "Article" | "NewsArticle" | "BlogPosting")
    }

    /// Meta, link, Open Graph and Twitter tags, one per line.
    pub fn meta_to_html(&self) -> String {
        let site = &self.site;
        let title = self.short_title();
        let canonical = self.canonical_url();
        let description = self.summary();
        let image = self.share_image();

        let mut html = String::from("<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
        let tag = |html: &mut String, attr: &str, key: &str, value: &str| {
            html.push_str(&format!("<meta {}=\"{}\" content=\"{}\">\n", attr, key, escape_html(value)));
        };

        html.push_str(&format!("<title>{}</title>\n", escape_html(&self.full_title())));
        if let Some(value) = &description {
            tag(&mut html, "name", "description", value);
        }
        tag(&mut html, "name", "robots", self.robots.as_ref().unwrap_or(&site.robots));
        if let Some(value) = self.author.as_ref().or(site.author.as_ref()) {
            tag(&mut html, "name", "author", value);
        }
        tag(&mut html, "name", "application-name", &site.name);
        if let Some(value) = &site.theme_color {
            tag(&mut html, "name", "theme-color", value);
        }

        html.push_str(&format!("<link rel=\"canonical\" href=\"{}\">\n", escape_html(&canonical)));
        if let Some((mime, href)) = &site.icon {
            html.push_str(&format!("<link rel=\"icon\" type=\"{}\" href=\"{}\">\n", escape_html(mime), escape_html(href)));
        }
        if let Some(href) = &site.apple_touch_icon {
            html.push_str(&format!("<link rel=\"apple-touch-icon\" href=\"{}\">\n", escape_html(href)));
        }
        if let Some(href) = &site.manifest {
            html.push_str(&format!("<link rel=\"manifest\" href=\"{}\">\n", escape_html(href)));
        }

        tag(&mut html, "property", "og:type", if self.is_article() { "article" } else { "website" });
        tag(&mut html, "property", "og:site_name", &site.name);
        tag(&mut html, "property", "og:title", &title);
        if let Some(value) = &description {
            tag(&mut html, "property", "og:description", value);
        }
        tag(&mut html, "property", "og:url", &canonical);
        tag(&mut html, "property", "og:locale", &site.locale);
        if let Some((url, alt)) = &image {
            tag(&mut html, "property", "og:image", url);
            if let Some(alt) = alt {
                tag(&mut html, "property", "og:image:alt", alt);
            }
        }
        if self.is_article() {
            if let Some(value) = &self.published {
                tag(&mut html, "property", "article:published_time", value);
            }
            if let Some(value) = &self.modified {
                tag(&mut html, "property", "article:modified_time", value);
            }
        }

        tag(&mut html, "name", "twitter:card", if image.is_some() { "summary_large_image" } else { "summary" });
        if let Some(value) = &site.twitter_site {
            tag(&mut html, "name", "twitter:site", value);
        }
        tag(&mut html, "name", "twitter:title", &title);
        if let Some(value) = &description {
            tag(&mut html, "name", "twitter:description", value);
        }
        if let Some((url, alt)) = &image {
            tag(&mut html, "name", "twitter:image", url);
            if let Some(alt) = alt {
                tag(&mut html, "name", "twitter:image:alt", alt);
            }
        }

        if let Some(token) = &site.bing_token {
            tag(&mut html, "name", "msvalidate.01", token);
        }
        if let Some(token) = &site.google_token {
            tag(&mut html, "name", "google-site-verification", token);
        }

        html
    }

    /// The JSON-LD graph: Organization, WebSite, the page, its breadcrumbs and your own nodes.
    pub fn json_ld(&self) -> Result<Value, SeoError> {
        let site = &self.site;
        let canonical = self.canonical_url();
        let title = self.short_title();
        let home = site.url("/");
        let organization_id = format!("{home}#organization");
        let website_id = format!("{home}#website");
        let page_id = format!("{canonical}#webpage");
        let breadcrumb_id = format!("{canonical}#breadcrumb");
        let language = site.locale.replace('_', "-");

        let node = |schema: &str, id: &str| GraphEntity {
            id: Some(id.to_string()),
            typedir: TypeDirectory::Custom(schema.to_string()),
            ..Default::default()
        };

        let mut organization = node("Organization", &organization_id);
        organization.name = Some(site.name.clone());
        organization.url = Some(home.clone());
        organization.logo = site.logo.as_ref().map(|logo| json!(site.url(logo)));
        organization.same_as = (!site.same_as.is_empty()).then(|| json!(site.same_as));

        let mut website = node("WebSite", &website_id);
        website.name = Some(site.name.clone());
        website.url = Some(home.clone());
        website.description = site.description.clone();
        website.in_language = Some(language.clone());
        website.publisher = Some(json!({ "@id": organization_id }));

        let mut page = node(&self.schema, &page_id);
        page.name = Some(title.clone());
        page.url = Some(canonical.clone());
        page.description = self.summary();
        page.in_language = Some(language);
        page.is_part_of = Some(json!({ "@id": website_id }));
        page.image = self.share_image().map(|(url, _)| json!(url));
        page.date_published = self.published.clone();
        page.date_modified = self.modified.clone();
        if self.is_article() {
            page.headline = Some(title.clone());
            page.publisher = Some(json!({ "@id": organization_id }));
            page.main_entity_of_page = Some(json!(canonical));
            page.author = self.author.as_ref().or(site.author.as_ref()).map(|name| json!({ "@type": "Person", "name": name }));
        }

        let breadcrumb = (!self.breadcrumbs.is_empty()).then(|| {
            page.breadcrumb = Some(json!({ "@id": breadcrumb_id }));
            let items: Vec<Value> = self
                .breadcrumbs
                .iter()
                .cloned()
                .chain([(title.clone(), canonical.clone())])
                .enumerate()
                .map(|(index, (name, url))| json!({ "@type": "ListItem", "position": index + 1, "name": name, "item": url }))
                .collect();
            let mut list = node("BreadcrumbList", &breadcrumb_id);
            list.item_list_element = Some(Value::Array(items));
            list
        });

        let graph: Vec<&GraphEntity> = [&organization, &website, &page]
            .into_iter()
            .chain(breadcrumb.as_ref())
            .chain(self.entities.iter())
            .collect();

        Ok(json!({ "@context": "https://schema.org", "@graph": serde_json::to_value(graph)? }))
    }

    /// [`json_ld`](Self::json_ld) as a script tag.
    pub fn json_ld_to_html(&self) -> Result<String, SeoError> {
        // "<" only appears inside JSON strings, so no value can end the script tag.
        let json = serde_json::to_string(&self.json_ld()?)?.replace('<', "\\u003c");
        Ok(format!("<script type=\"application/ld+json\">{json}</script>\n"))
    }

    /// Everything for `<head>`: [`meta_to_html`](Self::meta_to_html) and the JSON-LD.
    pub fn head(&self) -> Result<String, SeoError> {
        let mut html = self.meta_to_html();
        html.push_str(&self.json_ld_to_html()?);
        Ok(html)
    }

}


/// `"hello-world"` and `"hello%20world"` become `"Hello world"`.
pub(crate) fn humanize(segment: &str) -> String {
    let mut bytes = Vec::with_capacity(segment.len());
    let mut rest = segment.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        let decoded = (byte == b'%' && tail.len() >= 2)
            .then(|| std::str::from_utf8(&tail[..2]).ok().and_then(|hex| u8::from_str_radix(hex, 16).ok()))
            .flatten();
        match decoded {
            Some(value) => {
                bytes.push(value);
                rest = &tail[2..];
            }
            None => {
                bytes.push(byte);
                rest = tail;
            }
        }
    }
    let text = String::from_utf8_lossy(&bytes).replace(['-', '_'], " ");
    let mut characters = text.trim().chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}
