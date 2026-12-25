//! Wrapper for [salvo](https://salvo.rs) with sqlx, handlebars, markdown, uiicons & SEO rendering.
//!
//! Nothing is on by default (`default = []`). Turn on what you use.
//!
//! | Feature | Enables |
//! | --- | --- |
//! | `db` | [`database`]: `sqlx::AnyPool` with Postgres and SQLite drivers |
//! | `db-pg` | [`database`]: `sqlx::PgPool` (wins over `db-sqlite`) |
//! | `db-sqlite` | [`database`]: `sqlx::SqlitePool` |
//! | `db-types` | sqlx `json`, `uuid`, `ipnet`, `time` (on with every `db*`) |
//! | `docs` | OpenAPI docs via `WebServer::add_oapi`, `DocsStore`; implies `fsread` |
//! | `md` | [`markdown`]; implies `fsread` |
//! | `templates` | [`templates`] with Handlebars and icons; implies `fsread` |
//! | `templates-build` | [`build`] generates the `uiicons` embed |
//! | `seo` | [`seo`] meta tags and JSON-LD from one base (`SiteMeta`) |
//! | `seo-google` | Google JSON-LD types, use with `seo` |
//! | `sitemap` | [`sitemap`] and `#[sitemap]`; with `seo` also `router.seo(site)` |
//! | `proxy` | `ReverseProxy` |
//! | `acme` | `Acme`: automatic Let's Encrypt certificates for `WebServer`, `ReverseProxy` and any router |
//! | `all` | every module above with `db` |
//! | `all-pg` | every module above with `db-pg` |
//!
//! File access ([`fsread`], built on [`ufs`](https://github.com/p1mo/ufs)):
//!
//! | Feature | Enables in `ufs` |
//! | --- | --- |
//! | `fsread` | `bind_dir!`, `UFS`, `Statics`, ULZ1 compression |
//! | `fsread-par` | `parallel` (Rayon) |
//! | `fsread-mmap` | `mmap` |
//! | `fsread-lz4`, `fsread-zstd`, `fsread-brotli`, `fsread-deflate` | `compression-*` |
//! | `fsread-archives` | `fsread-archive-zip` + `-tar` + `-7z` |
//! | `fsread-archive-zip`, `-tar`, `-7z`, `-tar-bz2`, `-tar-zst`, `-cpio`, `-iso`, `-xar`, `-udf`, `-rar` | `archive-*` |
//! | `fsread-async`, `fsread-tokio` | `async`, `tokio` |
//! | `fsread-remote` | `remote` (OpenDAL, in-memory service only; implies Tokio) |
//! | `fsread-remote-http`, `-sftp`, `-ftp`, `-webdav`, `-s3`, `-gcs`, `-azure` | `remote-*` |

pub extern crate salvo;

pub mod server;
pub use server::*;



pub mod inject;
pub use inject::*;



#[cfg(any(feature = "db", feature = "db-pg", feature = "db-sqlite"))]
pub mod database;
#[cfg(any(feature = "db", feature = "db-pg", feature = "db-sqlite"))]
pub use database::*;



#[cfg(feature = "fsread")]
pub mod fsread;
#[cfg(feature = "fsread")]
pub use fsread::*;



#[cfg(feature = "md")]
pub mod markdown;
#[cfg(feature = "md")]
pub use markdown::*;



#[cfg(feature = "seo")]
pub mod seo;
#[cfg(feature = "seo")]
pub use seo::*;



#[cfg(feature = "sitemap")]
pub mod sitemap;
#[cfg(feature = "sitemap")]
pub use sitemap::*;



#[cfg(feature = "templates")]
pub mod templates;
#[cfg(feature = "templates")]
pub use templates::*;
#[cfg(feature = "templates")]
pub use handlebars;


pub fn build() -> Result<(), Error> {

    #[cfg(feature = "templates-build")]
    uiicons::build()?;

    Ok(())
}



pub use tokio;




#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Fmt(#[from] std::fmt::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    ParseIntError(#[from] std::num::ParseIntError),
    #[error(transparent)]
    SerdeJson(#[from] serde_json::Error),

    #[cfg(any(feature = "templates", feature = "templates-build"))]
    #[error(transparent)]
    UiIconsError(#[from] uiicons::Error),
    
    #[error(transparent)]
    ServerError(#[from] ServerError),
    
    #[cfg(feature = "proxy")]
    #[error(transparent)]
    ProxyError(#[from] ProxyError),
    
    #[error(transparent)]
    InjectError(#[from] InjectError),

    #[cfg(feature = "acme")]
    #[error(transparent)]
    AcmeError(#[from] AcmeError),

    #[cfg(feature = "fsread")]
    #[error(transparent)]
    FsError(#[from] FsError),

    #[cfg(any(feature = "db", feature = "db-pg", feature = "db-sqlite"))]
    #[error(transparent)]
    DatabaseError(#[from] DatabaseError),

    #[cfg(feature = "md")]
    #[error(transparent)]
    MarkdownError(#[from] MarkdownError),
    
    #[cfg(feature = "seo")]
    #[error(transparent)]
    SeoError(#[from] SeoError),
    
    #[cfg(feature = "docs")]
    #[error(transparent)]
    DocsError(#[from] DocsError),
    
    #[cfg(feature = "templates")]
    #[error(transparent)]
    TemplatesError(#[from] TemplatesError),
}