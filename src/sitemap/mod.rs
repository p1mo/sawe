//! Sitemap generation for [Salvo](https://salvo.rs) 1.2 routers.
//!
//! Put [`sitemap`] above `#[handler]`. Walk the finished router with
//! [`RouterSitemap::sitemap`]. `<loc>` comes from the route. `changefreq`,
//! `priority`, and `lastmod` come from the attribute. A description is taken
//! from `description = "..."` or from the handler's doc comment and written
//! as an XML comment, because the sitemap protocol has no description tag.
//!
//! # Example
//!
//! ```
//! use salvo::prelude::*;
//! use sawe::sitemap::prelude::*;
//!
//! /// Public writer profile.
//! #[sitemap(
//!     name = "show_writer",
//!     description = "Writer profile",
//!     changefreq = "weekly",
//!     priority = 0.8,
//!     lastmod = "2026-12-06",
//! )]
//! #[handler]
//! async fn show_writer(_req: &mut Request) {}
//!
//! fn main() -> Result<(), sawe::sitemap::SitemapError> {
//!     let router = Router::with_path("/writers").get(show_writer);
//!     let sitemap = router.sitemap("https://example.com")?;
//!     assert!(sitemap.to_xml().contains("https://example.com/writers"));
//!     assert_eq!(sitemap.to_xml(), sitemap.to_string());
//!     Ok(())
//! }
//! ```

#![deny(missing_docs)]

extern crate self as salvo_sitemap;

mod discover;
mod error;
mod freq;
mod record;
mod sitemaps;
mod xml;

#[cfg(feature = "seo")]
pub(crate) use discover::page_records;
pub use error::SitemapError;
pub use freq::{is_w3c_datetime, ChangeFreq, Priority};
pub use sitemaps::{RouterSitemap, Sitemap, SitemapUrl};

#[doc(hidden)]
pub use inventory;

#[doc(hidden)]
pub use record::SitemapRecord;

/// Attach sitemap fields to a Salvo handler.
///
/// Put this attribute directly above `#[handler]` or `#[endpoint]`. The route's
/// `<loc>` still comes from the router. These fields are the ones the sitemap
/// protocol allows, plus a description:
///
/// - `name` — label for [`Sitemap::add_named`] and [`Sitemap::by_name`]. Defaults
///   to the function name.
/// - `description` — written as an XML comment. Defaults to the handler's doc comment.
/// - `changefreq` — `always`, `hourly`, `daily`, `weekly`, `monthly`, `yearly`, or `never`.
/// - `priority` — a number from `0.0` to `1.0`.
/// - `lastmod` — `YYYY-MM-DD` or a W3C datetime.
/// - `exclude` — leave this handler out of the sitemap.
/// - `title`, `image`, `schema` — page title, share image and Schema.org type for
///   the automatic meta tags (features `seo` + `sitemap`).
/// - `noindex` — `robots: noindex` and not in the sitemap.
///
/// Parameter paths such as `/writers/{id}` are not emitted. Call
/// [`Sitemap::add_named`] with concrete URLs for those handlers.
pub use sawe_macros::sitemap;

/// Names needed at a handler and at the router.
pub mod prelude {
    pub use crate::{sitemap, ChangeFreq, RouterSitemap, Sitemap, SitemapError, SitemapUrl};
}
