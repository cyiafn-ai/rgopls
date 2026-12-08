//! Which files of a directory make up a Go package: a port of Go's
//! `go/build`.
//!
//! A file is part of a build when its name and the build constraints at
//! its top say so. [`Context`] is what a build is for, and
//! [`Context::match_file`] judges one file by both.

mod context;
mod header;
mod read;
mod syslist;
#[cfg(test)]
mod tests;

pub use context::{Context, Kind};
pub use header::Unmatched;
pub use read::ReadFault;
