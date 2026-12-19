//! rgopls: a drop-in replacement for gopls, the Go language server.

use std::env;
use std::io::{self, Write as _};
use std::process::ExitCode;
use std::time::SystemTime;

use rgopls::cli::{self, Exit, Run};
use rgopls::gocommand::Surroundings;
use rgopls::serve::{self, Setup};

/// Serves the editor on the standard streams until it leaves, as
/// `gopls serve` does, unless the command line `chosen` asks for more
/// than is built.
fn served(chosen: &Run<'_>) -> Exit {
    if let Some(exit) = serve::refusal(chosen) {
        return exit;
    }
    let mcp = match serve::mcp_address(chosen).map(serve::listen).transpose() {
        Ok(mcp) => mcp,
        Err(exit) => return exit,
    };
    let listening = mcp.as_ref().and_then(|listener| listener.local_addr().ok());
    if let Some(address) = listening {
        drop(
            io::stderr()
                .lock()
                .write_all(serve::listening(&address.to_string()).as_bytes()),
        );
    }
    // gopls reports an empty path when it cannot tell where it is.
    let executable = env::current_exe().unwrap_or_default();
    let setup = Setup {
        executable: executable.to_string_lossy().into(),
        now: SystemTime::now,
        host: Surroundings::new(env::vars_os()),
    };
    let mut exit = serve::run(io::stdin(), io::stdout(), setup, mcp);
    if listening.is_some() {
        exit.err.insert_str(0, serve::EXITING);
    }
    exit
}

/// Does what the arguments of the program ask for, and returns what is
/// left to print and the exit code.
fn answer(args: &[&str]) -> Exit {
    match cli::decide(args) {
        Ok(chosen) if chosen.command.path == "gopls serve" => served(&chosen),
        Ok(chosen) => rgopls::run(&chosen),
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
