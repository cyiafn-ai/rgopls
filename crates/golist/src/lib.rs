//! The packages of a Go module and what they import, as `go list`
//! reports them to gopls, found without running the `go` command.
//!
//! [`list()`] answers one call of `go list -e -deps -compiled -json` for a
//! module, a workspace or a folder without either, with the modules of
//! the module cache that they require. It reads directories and files
//! through [`Files`], so the caller decides what a file holds: the disk
//! ([`Disk`]), or the text an editor has open. For anything it cannot
//! answer exactly as the `go` command does, it answers [`NeedsGo`] with
//! the reason, and the caller runs the `go` command.

mod checks;
mod disk;
mod embed;
mod fault;
mod files;
mod glob;
mod godebug;
mod gomod;
mod gopathfind;
mod gopathmatch;
mod gopathmode;
mod ignore;
mod importer;
mod linking;
mod list;
mod load;
mod loader;
mod locate;
mod mains;
mod modcache;
mod modgraph;
mod modinfo;
mod modpath;
mod modules;
mod named;
mod needs;
mod order;
mod package;
mod paths;
mod pattern;
mod print;
mod read;
mod recompile;
mod replace;
mod request;
mod requires;
mod resolve;
mod roots;
mod session;
mod summary;
mod sums;
mod testfuncs;
mod tidy;
mod tree;
mod variants;
mod vendor;
mod visible;
mod work;

#[cfg(test)]
mod tests;

pub use disk::Disk;
pub use files::{Entry, Files, Folder, Kind};
pub use glob::{BadPattern, matches as match_path};
pub use gomod::{Module, Root};
pub use ignore::Ignores;
pub use list::{Listing, list};
pub use modcache::Release;
pub use modinfo::Required;
pub use needs::NeedsGo;
pub use package::{Compiled, ErrorId, Mapped, Owner, Package, PackageError, TESTMAIN};
pub use replace::{Line, Replacement};
pub use request::{ModuleMode, Proxy, Request, Toolchain, WorkFile};
