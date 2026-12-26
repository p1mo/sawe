//! Embedded and runtime file access, backed by [`ufs`].
//!
//! `bind_dir!` embeds a directory at compile time, [`Statics`] / [`UFS::statics`]
//! read one while the program runs. Both end up as a [`UFS`] collection.
//!
//! ```ignore
//! let layouts: sawe::UFS = sawe::bind_dir!("layouts", root = true);
//! ```
//!
//! Paths of embedded entries are relative and use `/`. Paths of runtime
//! entries are absolute.
//!
//! Everything else in `ufs` (compression helpers, archive limits, ...) is
//! reachable as `sawe::ufs`. The optional parts are switched on with the
//! `fsread-*` features, see the crate docs.

pub use ufs::{self, bind_dir, Algorithm, Entry, EntryReader, Limits, Statics, Walker, UFS};
pub use ufs::Error as FsError;

/// Needs `fsread-tokio`.
#[cfg(feature = "fsread-tokio")]
pub use ufs::{EntryAsyncReader, WalkStream};

/// Needs one of the `fsread-remote*` features.
#[cfg(feature = "fsread-remote")]
pub use ufs::Remote;

/// Former name of [`UFS`].
pub type Directory = UFS;
