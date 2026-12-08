//! rgopls: a drop-in replacement for gopls, the Go language server.

use std::io::{self, Write as _};
use std::process::ExitCode;

/// The line printed until the language server exists.
const BANNER: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"), "\n");

fn main() -> ExitCode {
    match io::stdout().lock().write_all(BANNER.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
