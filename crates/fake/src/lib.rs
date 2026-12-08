//! What gopls's tests run a language server in: a port of
//! `gopls/internal/test/integration/fake`.
//!
//! A [`Sandbox`] is a directory with the files of a test, a Go proxy that
//! serves the modules of the test from disk, and an empty `GOPATH`. An
//! [`Editor`] speaks the Language Server Protocol to a server as a
//! person's editor would, and keeps what the server tells it in a
//! [`State`].

mod config;
mod editor;
mod fault;
mod proxy;
#[cfg(test)]
mod recorder;
#[cfg(test)]
mod replay;
mod sandbox;
mod state;
#[cfg(test)]
mod tests;
mod zip;

pub use config::Config;
pub use editor::Editor;
pub use fault::EditorError;
pub use sandbox::{Entry, Sandbox, Variable};
pub use state::{Notice, State};
