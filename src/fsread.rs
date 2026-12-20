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

pub use ufs::{self, bind_dir, Algorithm, Entry, Limits, Statics, Walker, UFS};
pub use ufs::Error as FsError;

/// Former name of [`UFS`].
pub type Directory = UFS;
