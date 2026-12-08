//! What gopls's tests run a language server in: a port of
//! `gopls/internal/test/integration/fake`.
//!
//! A [`Sandbox`] is a directory with the files of a test, a Go proxy that
//! serves the modules of the test from disk, and an empty `GOPATH`.

mod proxy;
mod sandbox;
#[cfg(test)]
mod tests;
mod zip;

pub use sandbox::{Entry, Sandbox, Variable};
