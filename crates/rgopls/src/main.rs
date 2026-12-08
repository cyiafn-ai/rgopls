//! rgopls: a drop-in replacement for gopls, the Go language server.

use std::env;
use std::io::{self, Write as _};
use std::process::ExitCode;

use rgopls::cli::{self, Exit};

/// What to print for the arguments of the program, and the exit code.
fn answer(args: &[&str]) -> Exit {
    match cli::decide(args) {
        Ok(run) => {
            let path = run.command.path;
            let err = format!("rgopls: the command '{path}' is not built yet\n");
            Exit {
                code: 1,
                out: String::new(),
                err,
            }
        }
        Err(exit) => exit,
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let exit = answer(&args);
    // gopls does not look at whether its output was written, and exits
    // with the same code either way.
    drop(io::stdout().lock().write_all(exit.out.as_bytes()));
    drop(io::stderr().lock().write_all(exit.err.as_bytes()));
    ExitCode::from(exit.code)
}
