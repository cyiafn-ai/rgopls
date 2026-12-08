//! The marker tests of gopls.
//!
//! A marker test is a txtar archive: Go files with `//@name(args)` notes
//! that say what to ask the language server and what it must answer, the
//! expected output under `@name` files, and a few files that configure
//! the run. [`Test::load`] reads one as upstream's marker runner does.

mod action;
mod archive;
mod args;
#[cfg(test)]
mod cases;
mod changes;
mod codeaction;
mod completion;
#[cfg(test)]
mod crafted;
#[cfg(test)]
mod crafted_completion;
#[cfg(test)]
mod crafted_outline;
#[cfg(test)]
mod crafted_ranges;
#[cfg(test)]
mod crafted_tools;
#[cfg(test)]
mod crafted_walk;
mod fault;
mod flags;
mod golden;
mod hierarchy;
mod highlight;
mod inspect;
mod lenses;
mod locate;
mod markers;
mod named;
mod navigate;
mod outcome;
mod patch;
mod play;
mod ranges;
#[cfg(test)]
mod replay;
mod rewrite;
mod run;
mod skip;
mod suite;
mod symbols;
mod targets;
#[cfg(test)]
mod tests;
mod tokens;
mod tools;
mod wire;

pub use archive::{Kind, Placed, Test};
pub use fault::LoadError;
pub use flags::{FlagError, Flags, List, Switch, Text};
pub use outcome::Outcome;
pub use play::{Server, Setup, run};
pub use skip::{GO_MINOR, Host};
pub use suite::{Ended, Suite, against_list, listed, names, run_all, run_named};
