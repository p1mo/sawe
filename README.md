<div align="center">

# sawe

**A compact toolkit for building modern web applications with [Salvo](https://salvo.rs)**

[![Crates.io](https://img.shields.io/crates/v/sawe?style=for-the-badge)](https://crates.io/crates/sawe)
[![Documentation](https://img.shields.io/docsrs/sawe?style=for-the-badge)](https://docs.rs/sawe)
[![Deps.rs Repository Dependencies](https://img.shields.io/deps-rs/repo/github/p1mo/sawe?style=for-the-badge)](https://deps.rs/crate/sawe/latest)
[![License](https://img.shields.io/crates/l/sawe?style=for-the-badge)](LICENSE_MIT)

</div>

---

## Overview

`sawe` wraps the [Salvo](https://salvo.rs) web framework: one server type for HTTP/1, HTTP/2 and HTTP/3, plus feature-gated modules for files, templates, Markdown, databases, SEO, sitemaps, OpenAPI docs, reverse proxying and automatic certificates.

## Contents

- [Installation](#installation)
- [Feature flags](#feature-flags)
- [Server](#server)
- [Injecting values](#injecting-values)
- [Reverse proxy](#reverse-proxy)
- [Automatic certificates (ACME)](#automatic-certificates-acme)
- [Files (`fsread`)](#files-fsread)
- [Templates and icons](#templates-and-icons)
- [Markdown](#markdown)
- [Database](#database)
- [SEO and JSON-LD](#seo-and-json-ld)
- [Sitemap](#sitemap)
- [OpenAPI docs](#openapi-docs)
- [Build script](#build-script)
- [Errors](#errors)
- [Development](#development)
- [License](#license)

## Installation

```toml
[dependencies]
sawe = "0.1"
salvo = "1.3"   # needed by #[handler] and #[endpoint]
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Nothing is enabled by default. Add the features you use:

```toml
sawe = { version = "0.1", features = ["templates", "md", "proxy", "acme"] }
```

## Feature flags

### Modules

| Feature | Public API | Also enables |
| --- | --- | --- |
| *(none)* | `WebServer`, `ServerError`, `InjectExtension`, `InjectDepotExt`, `RouterInjectExt`, `InjectError`, `Error`, `build`, `salvo`, `tokio` | |
| `db` | `sawe::database` on `sqlx::AnyPool` (Postgres and SQLite) | `db-types` |
| `db-pg` | `sawe::database` on `sqlx::PgPool`, wins over `db-sqlite` | `db-types` |
| `db-sqlite` | `sawe::database` on `sqlx::SqlitePool` | `db-types` |
| `db-types` | sqlx `json`, `uuid`, `ipnet`, `time` | |
| `fsread` | `sawe::fsread`: `bind_dir!`, `UFS`, `Statics` | |
| `templates` | `sawe::templates`: `Templates`, `TemplatesDepotExt`, icons, `handlebars` | `fsread` |
| `templates-build` | `sawe::build()` generates the icon embed | |
| `md` | `sawe::markdown`: `Markdown`, `MarkdownDepot` | `fsread` |
| `docs` | `WebServer::add_oapi`, `DocsStore`, `DocsDepotExt` | `fsread` |
| `seo` | `sawe::seo`: `SiteMeta`, `PageMeta`, `Seo`, meta entities, `JsonLD`; with `sitemap` also `router.seo(site)` | |
| `seo-google` | Google JSON-LD types, use together with `seo` | |
| `sitemap` | `sawe::sitemap`: `#[sitemap]`, `Sitemap`, `RouterSitemap` | |
| `proxy` | `ReverseProxy`, `IntoListenIp`, `ProxyError` | |
| `acme` | `Acme`, `AcmeChallenge`, `AcmeError`, `WebServer::acme`, `ReverseProxy::run_acme` (with `proxy`) | |
| `all` | `db`, `docs`, `fsread-par`, `md`, `templates`, `templates-build`, `seo`, `seo-google`, `sitemap`, `proxy`, `acme` | |
| `all-pg` | like `all` with `db-pg` instead of `db` | |

### `fsread-*`

Each one enables `fsread` and switches on one optional part of [`ufs`](https://github.com/p1mo/ufs).

| Feature | `ufs` feature / effect |
| --- | --- |
| `fsread-par` | `parallel` (Rayon) |
| `fsread-mmap` | `mmap` |
| `fsread-lz4` | `compression-lz4` |
| `fsread-zstd` | `compression-zstd` |
| `fsread-brotli` | `compression-brotli` |
| `fsread-deflate` | `compression-deflate` |
| `fsread-archives` | zip, tar and 7z |
| `fsread-archive-zip` | `archive-zip` |
| `fsread-archive-tar` | `archive-tar` |
| `fsread-archive-7z` | `archive-7z` |
| `fsread-archive-tar-bz2` | `archive-tar-bz2` |
| `fsread-archive-tar-zst` | `archive-tar-zst` |
| `fsread-archive-cpio` | `archive-cpio` |
| `fsread-archive-iso` | `archive-iso` |
| `fsread-archive-xar` | `archive-xar` |
| `fsread-archive-udf` | `archive-udf` |
| `fsread-archive-rar` | `archive-rar` |
| `fsread-async` | `async` |
| `fsread-tokio` | `tokio`, exports `EntryAsyncReader` and `WalkStream` |
| `fsread-remote` | `remote` (OpenDAL, in-memory service), exports `Remote` |
| `fsread-remote-http` | `remote-http` |
| `fsread-remote-sftp` | `remote-sftp` |
| `fsread-remote-ftp` | `remote-ftp` |
| `fsread-remote-webdav` | `remote-webdav` |
| `fsread-remote-s3` | `remote-s3` |
| `fsread-remote-gcs` | `remote-gcs` |
| `fsread-remote-azure` | `remote-azure` |

## Server

`WebServer` serves HTTPS on one address over TCP (HTTP/1, HTTP/2) and QUIC (HTTP/3), and stops gracefully on Ctrl+C or `SIGTERM`.

```rust
use std::time::Duration;

use sawe::salvo::catcher::Catcher;
use sawe::salvo::prelude::*;
use sawe::WebServer;

#[handler]
async fn hello() -> &'static str {
    "hello"
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = WebServer::new(
        Router::new().get(hello),
        Catcher::default(),
        Some(Duration::from_secs(10)), // graceful shutdown timeout
        "0.0.0.0:8443",
        "tls/cert.pem",
        "tls/key.pem",
        None, // names for a self-signed certificate
    )?;

    server.run().await?;
    Ok(())
}
```

| Method | Description |
| --- | --- |
| `WebServer::new(router, catcher, timeout, addr, cert_path, keys_path, subject_alt_names)` | Parses `addr` and stores the settings. |
| `add_oapi(title, version, path, router)` | Adds an OpenAPI router (`docs`). |
| `acme(acme)` | Uses automatic certificates (`acme`). |
| `run()` | Serves until shutdown. |

**TLS:** if neither certificate nor key file exists, a self-signed pair is generated and written there. It is meant for local development. Keep the key out of version control.

## Injecting values

Put any `Clone + Send + Sync + 'static` value into each request's `Depot`.

```rust
use sawe::salvo::prelude::*;
use sawe::{InjectDepotExt, InjectError, InjectExtension, RouterInjectExt};

#[derive(Clone)]
struct Config {
    name: String,
}

#[handler]
async fn index(depot: &mut Depot) -> Result<String, InjectError> {
    let config = depot.extension::<Config>()?;
    let token = depot.extension_named::<String>("admin")?;
    Ok(format!("{} {}", config.name, token.len()))
}

pub fn router() -> Router {
    Router::new()
        .inject(Config { name: "sawe".into() })          // by type
        .inject_named("admin", String::from("secret"))   // by name
        .hoop(InjectExtension::new(42u32))               // long form
        .get(index)
}
```

| API | Description |
| --- | --- |
| `InjectExtension::new(value)` / `::named(name, value)` | Hoop storing the value by type or name. |
| `name()`, `value()`, `into_inner()` | Accessors on the hoop. |
| `router.inject(value)` / `inject_named(name, value)` | Shorthand on `Router`. |
| `depot.extension::<T>()` / `extension_named::<T>(name)` | Read it back, `Err(InjectError)` if missing. |
| `depot.has_extension::<T>()` | Whether a value of that type exists. |

A second value of the same type replaces the first unless it is named. Wrap expensive values in an `Arc`.

## Reverse proxy

Feature `proxy`. Routes by host name and listens on **80 and 443**. You pass only the IP.

```rust
use sawe::ReverseProxy;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut proxy = ReverseProxy::new("0.0.0.0");
    proxy.add_proxy("app.localhost", "http://127.0.0.1:3000");
    proxy.add_proxy("api.localhost", "http://127.0.0.1:4000");

    proxy.run(None, "tls/cert.pem", "tls/key.pem", None).await?;
    Ok(())
}
```

| API | Description |
| --- | --- |
| `ReverseProxy::new(ip)` | `&str`, `String`, `IpAddr`, `Ipv4Addr`, `Ipv6Addr` or `SocketAddr` (`IntoListenIp`). A port is ignored. |
| `add_proxy(domain, target)` | Adds a route. Returns `&mut Self`. |
| `domains()` / `listen_ip()` | The configured domains and IP. |
| `build()` | Only the Salvo `Router`, for your own server. |
| `run(timeout, cert_path, keys_path, subject_alt_names)` | Serves with certificate files. HTTP requests for proxied domains are redirected to HTTPS. |
| `run_acme(&acme, timeout)` | Serves with automatic certificates (`acme`). |

The original `Host` header is passed to the target. Binding to 80 and 443 usually needs elevated rights.

## Automatic certificates (ACME)

Feature `acme`. Gets and renews Let's Encrypt certificates, serves HTTPS and redirects HTTP.

```rust
use sawe::salvo::catcher::Catcher;
use sawe::salvo::prelude::*;
use sawe::{Acme, ReverseProxy, WebServer};

// reverse proxy: the proxied domains get certificates automatically
pub async fn proxy() -> Result<(), Box<dyn std::error::Error>> {
    let mut acme = Acme::new();
    acme.contact("admin@example.com").cache_path("tls/acme");

    let mut proxy = ReverseProxy::new("0.0.0.0");
    proxy.add_proxy("example.com", "http://127.0.0.1:3000");
    proxy.run_acme(&acme, None).await?;
    Ok(())
}

// WebServer: name the domains on `Acme`
pub async fn server(router: Router) -> Result<(), Box<dyn std::error::Error>> {
    let mut acme = Acme::new();
    acme.domain("example.com").staging(true);

    // certificate paths are ignored when `acme` is set
    let mut server = WebServer::new(router, Catcher::default(), None, "0.0.0.0:443", "unused", "unused", None)?;
    server.acme(acme);
    server.run().await?;
    Ok(())
}

// any router
pub async fn any(router: Router) -> Result<(), Box<dyn std::error::Error>> {
    let mut acme = Acme::new();
    acme.domain("example.com");
    acme.serve("0.0.0.0:443".parse()?, router, None, None).await?;
    Ok(())
}
```

| `Acme` method | Description |
| --- | --- |
| `contact(email)` | Address for expiry warnings. |
| `domain(name)` | Domain to certify. `run_acme` adds the proxied ones. |
| `cache_path(dir)` | Account key and certificates, default `acme`. Keep this folder. |
| `staging(bool)` | Let's Encrypt test servers (not trusted by browsers). |
| `directory(name, url)` | Another ACME authority. |
| `challenge(AcmeChallenge::Http01 \| TlsAlpn01)` | Default `Http01`. |
| `http_port(port)` | Redirect and challenge port, default 80. |
| `domains()` | Normalized, de-duplicated domains. |
| `serve(https_addr, router, catcher, timeout)` | Obtain certificates and serve. |

The domains must point to your machine, and ports 80 and 443 must be reachable. Test with `staging(true)` first. If the authority refuses, the error is only logged, so check the log on the first run.

## Files (`fsread`)

`sawe::fsread` re-exports [`ufs`](https://github.com/p1mo/ufs): `bind_dir!`, `UFS`, `Entry`, `EntryReader`, `Statics`, `Walker`, `Algorithm`, `Limits`, `FsError` and the crate itself as `sawe::ufs`. `Directory` is an alias for `UFS`.

```rust
use sawe::{bind_dir, UFS};

fn main() -> Result<(), sawe::FsError> {
    // compiled into the binary, relative to your Cargo.toml
    let embedded: UFS = bind_dir!("src", root = true);

    // read from disk at runtime (absolute entry paths)
    let on_disk = UFS::statics("src")?;

    for entry in embedded.iter().chain(on_disk.iter()) {
        println!("{} ({} bytes)", entry.path().display(), entry.content()?.len());
    }
    Ok(())
}
```

Compressed entries are decompressed on every `content()` call.

## Templates and icons

Feature `templates`. `Templates<K>` keeps file sets under keys and renders them with Handlebars. `K` is any `PartialEq` type.

```rust
use std::sync::Arc;

use sawe::salvo::prelude::*;
use sawe::{InjectExtension, StringExt, Templates, TemplatesDepotExt, UFS};

#[handler]
async fn page(depot: &mut Depot, res: &mut Response) {
    match depot.tpl_render("site", "**/index.hbs", &()) {
        Ok(html) => res.render(html.to_html()),
        Err(_) => res.status_code = Some(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

pub fn router() -> Result<Router, Box<dyn std::error::Error>> {
    let templates = Templates::<&str>::new(); // Arc<RwLock<Templates<_>>>
    templates.write().unwrap().add("site", UFS::statics("templates")?)?;

    Ok(Router::new()
        .hoop(InjectExtension::new(Arc::clone(&templates)))
        .get(page))
}
```

The `search` argument is a glob matched against the entry path, for example `**/index.hbs`.

**`Templates<K>`**

| Method | Description |
| --- | --- |
| `new()` / `new_with_icons(key, icons)` | Returns `Arc<RwLock<Templates<K>>>`. |
| `add(key, ufs)` | Register a file set. Keys are unique. |
| `get_entry(key)` / `find(key, search)` | The file set, or one file's bytes. |
| `icon_find(key, name)` / `icon_par_find(key, name)` | Icon bytes. |
| `render` / `render_to_write` | Render a file with data. |
| `render_with_context` / `render_with_context_to_write` | Render with a Handlebars `Context`. |
| `register_template(key, search, name)` / `register_template_str(name, source)` | Register named templates and partials. |
| `render_template(name, json)` | Render a registered template. |

**`TemplatesDepotExt<K>` on `Depot`:** `tpl_find`, `tpl_render`, `tpl_render_to_write`, `tpl_render_with_context`, `tpl_render_with_context_to_write`, `icons_find`, `icons_par_find`.

Also exported: `StringExt::to_html()`, `Context`, `EmbeddedIcons`, `embedded_icons!` and `sawe::handlebars`.

## Markdown

Feature `md`. Every file in a set is converted to HTML when you `add` it, then rendered as a Handlebars template on request.

```rust
use sawe::salvo::prelude::*;
use sawe::{Markdown, MarkdownDepot, RouterInjectExt, UFS};

#[handler]
async fn doc(depot: &mut Depot, res: &mut Response) {
    match depot.md_render("docs", "**/intro.md", &()) {
        Ok(html) => res.render(Text::Html(html)),
        Err(_) => res.status_code = Some(StatusCode::NOT_FOUND),
    }
}

pub fn router() -> Result<Router, Box<dyn std::error::Error>> {
    let markdown = Markdown::<&str>::new();
    markdown.write().unwrap().add("docs", UFS::statics("docs")?)?;

    Ok(Router::new().inject(markdown).get(doc))
}
```

| API | Description |
| --- | --- |
| `Markdown::new()` | Returns `Arc<RwLock<Markdown<K>>>`. |
| `set_options(Options)` / `set_plugins(Plugins)` | comrak settings, set before `add`. |
| `add(key, ufs)` / `add_with_plugins(key, ufs)` | Parse and store a file set. |
| `len`, `is_empty`, `keys`, `contains`, `index_of` | Inspect the registry. |
| `depot.md_find(key, search)` | The rendered HTML. |
| `depot.md_render(key, search, data)` | The HTML run through Handlebars. |

## Database

Features `db`, `db-pg` or `db-sqlite`. Named sqlx pools shared through the `Depot`. `sawe::sqlx` is re-exported.

```rust
use sawe::salvo::prelude::*;
use sawe::{ConnPoolOptions, Database, DatabaseDepotExt, DatabaseError, InjectDatabase};

#[handler]
async fn users(depot: &mut Depot) -> Result<String, DatabaseError> {
    let pool = depot.database("main").await?;
    let count: i64 = sawe::sqlx::query_scalar("select count(*) from users")
        .fetch_one(&pool)
        .await?;
    Ok(count.to_string())
}

pub async fn router(url: &str) -> Result<Router, DatabaseError> {
    let db = Database::<&str>::new();
    db.open_with("main", url, ConnPoolOptions::new().max_connections(20)).await?;

    Ok(Router::new().hoop(InjectDatabase::new(db)).get(users))
}
```

The example uses `sqlx::query_scalar`, so add `sqlx` to your own `Cargo.toml` if you need its macros or derives.

| API | Description |
| --- | --- |
| `ConnPool`, `ConnPoolOptions`, `DRIVER` | Types for the enabled driver. |
| `connect(url)` / `connect_with(url, options)` | Open a pool without storing it. |
| `install_drivers()` | Registers `AnyPool` drivers. |
| `Database::new()` | Empty registry, cheap to clone. |
| `open(key, url)` / `open_with(key, url, options)` | Connect and store. |
| `insert`, `get`, `require`, `contains`, `remove`, `keys`, `len`, `is_empty` | Manage pools. |
| `InjectDatabase::new(db)` | Hoop that adds the registry to requests. |
| `depot.database(key)` / `depot.registry::<K>()` | Pool or registry for the request. |

Returning `DatabaseError` from a handler renders a 500 without the driver message.

## SEO and JSON-LD

Feature `seo`, plus `seo-google` for Google types.

### Automatic meta

Set the site up once. With `seo` **and** `sitemap`, every route then gets its `<head>` from that base, the route and its `#[sitemap]` attribute.

```rust
use sawe::salvo::prelude::*;
use sawe::sitemap::prelude::*;
use sawe::{RouterSeoExt, SeoDepotExt, SiteMeta};

#[sitemap(title = "Blog", description = "All posts")]
#[handler]
async fn blog(depot: &mut Depot) -> Result<Text<String>, StatusError> {
    render(depot.page_meta().map_err(|_| StatusError::internal_server_error())?)
}

#[sitemap(schema = "BlogPosting", image = "/img/post.png")]
#[handler]
async fn post(req: &mut Request, depot: &mut Depot) -> Result<Text<String>, StatusError> {
    let mut page = depot.page_meta().map_err(|_| StatusError::internal_server_error())?;
    // only what the route can not know
    page.title(req.param::<String>("slug").unwrap_or_default())
        .published("2026-12-01")
        .author("Jane Doe");
    render(page)
}

fn render(page: sawe::PageMeta) -> Result<Text<String>, StatusError> {
    let head = page.head().map_err(|_| StatusError::internal_server_error())?;
    Ok(Text::Html(format!("<!doctype html><html><head>{head}</head><body></body></html>")))
}

pub fn router() -> Router {
    let mut site = SiteMeta::new("https://example.com", "Example");
    site.description("What the site is about")
        .image("/img/og.png")
        .logo("/img/logo.png")
        .theme_color("#14201f");

    Router::with_path("blog")
        .get(blog)
        .push(Router::with_path("{slug}").get(post))
        .seo(site) // call it last, on your root router
}
```

In a Handlebars template, insert the result unescaped: `{{{head}}}`.

What is filled in automatically:

| Value | Source, first match wins |
| --- | --- |
| title | handler, `title`, last path segment (`hello-world` → `Hello world`), site name |
| description | handler, `description` or the handler's doc comment, site |
| image | handler, `image`, site. With an image the Twitter card is `summary_large_image`. |
| canonical, `og:url` | `base_url` + request path without query. The `Host` header is never used. |
| `og:type` | `article` for `Article`, `NewsArticle`, `BlogPosting`, else `website` |
| robots | handler, `noindex`, site (`index, follow`) |
| modified date | handler, `lastmod` |
| JSON-LD | `Organization`, `WebSite`, the page, and `BreadcrumbList` from parent routes |

Doc comments become public descriptions when there is no `description`, so write them for visitors.

| API | Description |
| --- | --- |
| `SiteMeta::new(base_url, name)` | The base. Setters: `title_template`, `description`, `locale`, `image`, `image_alt`, `theme_color`, `author`, `robots`, `twitter_site`, `icon`, `apple_touch_icon`, `manifest`, `logo`, `same_as`, `bing_verification`, `google_verification`. |
| `site.page(path)` | A `PageMeta` without a router (`seo` alone). |
| `PageMeta` setters | `title`, `description`, `image`, `image_alt`, `schema`, `robots`, `noindex`, `author`, `published`, `modified`, `canonical`, `breadcrumbs`, `entity(GraphEntity)`. |
| `page.head()` | Meta tags and JSON-LD. |
| `meta_to_html()`, `json_ld()`, `json_ld_to_html()` | The single parts. |
| `full_title()`, `canonical_url()` | Computed values. |
| `router.seo(site)` / `SeoMeta::new(site, &router)` | Hoop that prepares the `PageMeta` of each request. |
| `depot.page_meta()` | The prepared copy (`SeoDepotExt`). |

### Manual meta

The meta entities have private fields. Build them with `Default` or deserialize them.

```rust
use sawe::{BaseEntity, GraphEntity, OpenGraphEntity, Seo, TwitterEntity, TypeDirectory};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base: BaseEntity = serde_json::from_value(serde_json::json!({
        "title": "My site",
        "description": "What it does",
        "canonical": "https://example.com/"
    }))?;

    let seo = Seo::new(None, None); // bing token, google token
    seo.set_base_entity(base);
    seo.set_og_entity(OpenGraphEntity::default());
    seo.set_twitter_entity(TwitterEntity::default());
    println!("{}", seo.meta_to_html());

    let jsonld = sawe::JsonLD::new_graph(
        vec![GraphEntity::default()],
        "https://example.com/#website",
        TypeDirectory::Custom("WebSite".into()),
    );
    println!("{}", seo.meta_to_html_with_jsonld(jsonld)?);
    Ok(())
}
```

This example also needs `serde_json` in your dependencies.

| API | Description |
| --- | --- |
| `BaseEntity` | `title`, `description`, `author`, `robots`, `googlebot`, `application_name`, `theme_color`, `canonical`, `icon` (mime, href), `apple_touch_icon`, `manifest`. |
| `OpenGraphEntity`, `TwitterEntity` | Fields use the `og:*` and `twitter:*` names when deserialized. |
| `Seo::new(bing_token, google_token)` | Meta and JSON-LD holder. |
| `set_base_entity`, `set_og_entity`, `set_twitter_entity` | Set the entities. |
| `set_json_grapth`, `push_json_grapth` | Edit the stored JSON-LD graph. |
| `json_to_html()` | The stored graph as a script tag. |
| `meta_to_html()` | Meta and verification tags. |
| `meta_to_html_with_jsonld(jsonld)` | The same plus the given JSON-LD script tag. |
| `bing_verification()`, `google_verification()` | Single verification tags. |
| `JsonLD::new_graph`, `set_grapth`, `push_grapth` | Build a `@graph`. |
| `JsonLD::to_string(script_tag)` / `to_string_pretty(script_tag)` | Serialize. |
| `GraphEntity` | Typed Schema.org properties (vocabulary 30.1). |
| `TypeDirectory` | Grouped types (`General`, `Websites`, `Organizations`, `Products`, …) and `Custom(String)`. |

All values are HTML-escaped in the output.

## Sitemap

Feature `sitemap`. Builds `sitemap.xml` from the static `GET` routes of a router.

```rust
use sawe::salvo::prelude::*;
use sawe::sitemap::prelude::*;

/// Start page.
#[sitemap(name = "home", changefreq = "weekly", priority = 1.0, lastmod = "2026-12-01")]
#[handler]
async fn home() -> &'static str {
    "home"
}

#[sitemap(name = "post", changefreq = "monthly")]
#[handler]
async fn post() -> &'static str {
    "post"
}

fn main() -> Result<(), SitemapError> {
    let router = Router::new()
        .get(home)
        .push(Router::with_path("posts/{id}").get(post));

    let mut sitemap = router.sitemap("https://example.com")?;
    sitemap.add_named("/posts/1", "post")?; // parameter routes are added by hand
    println!("{}", sitemap.to_xml());
    Ok(())
}
```

**`#[sitemap(...)]`** goes directly above `#[handler]` or `#[endpoint]`: `name`, `description` (default: doc comment), `changefreq`, `priority` (0.0 to 1.0), `lastmod` (`YYYY-MM-DD` or W3C datetime), `exclude`. For [automatic meta](#seo-and-json-ld): `title`, `image`, `schema`, `noindex` (also leaves the route out of the sitemap).

| API | Description |
| --- | --- |
| `router.sitemap(base_url)` | Discover routes (`RouterSitemap`). |
| `add_path(path)` / `add_named(path, name)` | Add concrete URLs. |
| `urls`, `by_path`, `by_name`, `iter_named`, `len`, `is_empty` | Query entries. |
| `to_xml()` / `render()` / `Display` | Output XML. |
| `SitemapUrl` | `path`, `name`, `description`, `lastmod`, `changefreq`, `priority` and the `set_name`, `set_description`, `set_lastmod` setters. |
| `ChangeFreq`, `Priority`, `is_w3c_datetime`, `SitemapError` | Value types and errors. |

Routes with `{param}` or `*`, non-`GET` routes and host, scheme or port filtered routes are not discovered.

## OpenAPI docs

Feature `docs`. `add_oapi` publishes the OpenAPI JSON of a router and keeps it in a `DocsStore` that handlers can render with the built-in layout.

```rust
use sawe::salvo::catcher::Catcher;
use sawe::salvo::oapi::endpoint;
use sawe::salvo::prelude::*;
use sawe::{DocsDepotExt, WebServer, DEFAULT_DOCS_FILE};

#[endpoint]
async fn ping() -> &'static str {
    "pong"
}

#[handler]
async fn docs_page(depot: &mut Depot, res: &mut Response) {
    match depot.docs_render("/api-doc/openapi.json", DEFAULT_DOCS_FILE) {
        Ok(html) => res.render(Text::Html(html)),
        Err(_) => res.status_code = Some(StatusCode::NOT_FOUND),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = WebServer::new(
        Router::with_path("docs").get(docs_page),
        Catcher::default(),
        None,
        "0.0.0.0:8443",
        "tls/cert.pem",
        "tls/key.pem",
        None,
    )?;

    server.add_oapi("My API", "1.0.0", "/api-doc/openapi.json", Router::with_path("api/ping").get(ping));
    server.run().await?;
    Ok(())
}
```

| API | Description |
| --- | --- |
| `DocsStore::new`, `add`, `get`, `docs_render` | The stored documents and layout renderer. |
| `depot.docs_find(path)` | The `OpenApi` registered under `path`. |
| `depot.docs_render(path, template_glob)` | Render it, usually with `DEFAULT_DOCS_FILE`. |
| `ArcDocsStore`, `DocsError` | Shared store type and errors. |

## Build script

With `templates-build`, call `sawe::build()` from `build.rs` to generate the `uiicons` embed, then load it with `sawe::embedded_icons!()`.

```toml
[build-dependencies]
sawe = { version = "0.1", features = ["templates-build"] }
```

```rust
fn main() -> Result<(), sawe::Error> {
    sawe::build()
}
```

## Errors

Each module has its own error type: `ServerError`, `InjectError`, `ProxyError`, `AcmeError`, `DatabaseError`, `TemplatesError`, `MarkdownError`, `DocsError`, `SeoError`, `SitemapError` and `FsError`. All except `SitemapError` convert into `sawe::Error`.

## Development

Clone the repository to work with the source code:

```bash
git clone https://github.com/p1mo/sawe.git
cd sawe
```

Check the default build and the complete feature set:

```bash
cargo check
cargo check --features all
cargo test --features all
cargo fmt -- --check
```

## License

`sawe` is dual-licensed. You may choose either:

- [MIT License](LICENSE_MIT)
- [Apache License, Version 2.0](LICENSE_APACHE-2.0)

---

<div align="center">

**Built on [Salvo](https://salvo.rs) · [crates.io](https://crates.io/crates/sawe) · [API documentation](https://docs.rs/sawe)**

</div>
