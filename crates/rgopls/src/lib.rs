//! rgopls: a drop-in replacement for gopls, the Go language server.
//!
//! The binary is a thin shell around this library.

pub mod cli;
mod duration;
pub mod filters;
pub mod gocommand;
pub mod golang;
pub mod kind;
pub mod load;
pub mod metadata;
mod oserror;
mod platform;
pub mod serve;
pub mod settings;
pub mod typecheck;
pub mod version;
pub mod views;

use cli::{Exit, Run};

/// Runs the command of `chosen` and returns what it prints and its
/// exit code. This is for every command but the server, which needs
/// the standard streams: see [`serve::run`].
#[must_use]
pub fn run(chosen: &Run<'_>) -> Exit {
    match chosen.command.path {
        "gopls version" => version::run(chosen),
        path => cli::not_built(&format!("the command '{path}'")),
    }
}
