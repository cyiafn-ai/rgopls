//! Which files of a directory make up a Go package: a port of Go's
//! `go/build` and `go/build/constraint`.
//!
//! A file is part of a build when its name and the build constraints at
//! its top say so. [`Context`] is what a build is for, [`constraint`]
//! reads the constraints, and [`Context::match_file`] puts the two
//! together for one file.

pub mod constraint;
mod context;
mod header;
mod read;
mod syslist;
#[cfg(test)]
mod tests;

pub use context::{Context, Kind};
pub use header::Unmatched;
pub use read::ReadFault;
