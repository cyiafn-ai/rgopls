//! rgopls: a drop-in replacement for gopls, the Go language server.
//!
//! The binary is a thin shell around this library.

pub mod cli;
mod duration;
pub mod serve;
pub mod settings;
