//! Which files of a directory make up a Go package: a port of Go's
//! `go/build`.
//!
//! A file is part of a build when its name and the build constraints at
//! its top say so. [`Context`] is what a build is for, and
//! [`Context::match_file`] judges one file by both.

mod cgo;
mod context;
mod gofile;
mod header;
mod import;
mod importcomment;
mod list;
mod package;
mod read;
mod scan;
mod scandir;
mod syslist;
#[cfg(test)]
mod tests;

pub use cgo::CgoFault;
pub use context::Context;
pub use gofile::{GoFile, Located, Place, Raw, Wrong};
pub use header::{Header, Leading, Unmatched, Unread, leading};
pub use import::Flavour;
pub use list::{Declared, Kind, List, Part};
pub use package::{Clash, DebugLine, Declaration, Fault, Listed, Package, Position, SyntaxError};
pub use scan::{Scanned, Top};
pub use scandir::{DirImports, ScanFault};
