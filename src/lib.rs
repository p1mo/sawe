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