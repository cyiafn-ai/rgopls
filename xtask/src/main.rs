//! Quality gates for the rgopls workspace, run by the git hooks.
//!
//! `cargo xtask check` is the whole gate; `CLAUDE.md` in this crate explains
//! each command and check.

mod checks;
mod gate;
mod git;
mod lexer;
mod process;
mod workspace;

use std::env;
use std::io::{self, Read as _, Write as _};
use std::process::ExitCode;

use workspace::Workspace;

/// What to print when the arguments name no known command.
const USAGE: &str =
    "usage: cargo xtask <check | guard | install-hooks | hook pre-commit | hook pre-push>";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let Err(message) = run(&args) else {
        return ExitCode::SUCCESS;
    };
    match writeln!(io::stderr().lock(), "{message}") {
        Ok(()) => ExitCode::FAILURE,
        Err(_) => ExitCode::from(2),
    }
}

fn run(args: &[&str]) -> Result<(), String> {
    let workspace = Workspace::load()?;
    let root = workspace.root();
    match args {
        ["guard"] => gate::guard(&workspace),
        ["check"] => {
            git::ensure_hooks_installed(root)?;
            gate::check(&workspace)
        }
        ["install-hooks"] => git::install_hooks(root),
        ["hook", "pre-commit"] => {
            git::ensure_topic_branch(root)?;
            git::ensure_index_matches_worktree(root)?;
            gate::check(&workspace)
        }
        ["hook", "pre-push"] => {
            let mut updates = String::new();
            io::stdin()
                .read_to_string(&mut updates)
                .map_err(|error| format!("cannot read the pushed refs: {error}"))?;
            git::ensure_pushable(root, &updates)?;
            gate::check(&workspace)
        }
        _ => Err(USAGE.to_owned()),
    }
}
