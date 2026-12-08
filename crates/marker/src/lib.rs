//! The marker tests of gopls.
//!
//! A marker test is a txtar archive: Go files with `//@name(args)` notes
//! that say what to ask the language server and what it must answer, the
//! expected output under `@name` files, and a few files that configure
//! the run. [`Test::load`] reads one as upstream's marker runner does.

mod archive;
mod fault;
mod flags;
mod suite;
#[cfg(test)]
mod tests;

pub use archive::{Kind, Placed, Test, Variable};
pub use fault::LoadError;
pub use flags::{FlagError, Flags, List, Switch, Text};
pub use suite::names;
