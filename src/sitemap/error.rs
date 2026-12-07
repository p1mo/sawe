use thiserror::Error;

/// Failure while building or editing a sitemap.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SitemapError {
    /// `base_url` was not an absolute URL.
    #[error("invalid sitemap base url: {0}")]
    BaseUrl(#[from] url::ParseError),

    /// Priority was outside the sitemap range `0.0..=1.0`.
    #[error("sitemap priority {priority} is outside 0.0..=1.0")]
    Priority {
        /// The rejected value.
        priority: f32,
    },

    /// `lastmod` was not a sitemap W3C date or datetime.
    #[error("invalid sitemap lastmod {value:?}; use YYYY-MM-DD or a W3C datetime")]
    LastMod {
        /// The rejected value.
        value: String,
    },

    /// `changefreq` was not one of the seven protocol values.
    #[error(
        "invalid changefreq {value:?}; expected always, hourly, daily, weekly, monthly, yearly, or never"
    )]
    ChangeFreq {
        /// The rejected value.
        value: String,
    },

    /// [`crate::Sitemap::add_named`] did not find a `#[sitemap(name = "...")]` handler.
    #[error("no sitemap handler is named {name:?}")]
    UnknownName {
        /// The name that was requested.
        name: String,
    },

    /// More than one handler registered the same sitemap name.
    #[error("sitemap name {name:?} matches more than one handler")]
    AmbiguousName {
        /// The name that was requested.
        name: String,
    },
}
