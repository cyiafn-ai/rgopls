//! The command `gopls version`: the build of gopls that rgopls stands
//! in for, as text or as JSON.

use std::iter;

use super::modules::{DEPS, GO_VERSION, MAIN};
use super::{Module, build};
use crate::cli::{self, Exit, Run};

/// Appends the line that gopls's `printModuleInfo` writes for `module`.
fn line(out: &mut String, module: &Module) {
    let Module { path, version, sum } = *module;
    out.extend(["    ", path, "@", version, " ", sum, "\n"]);
}

/// The build as gopls writes it for people: the program and its
/// version, and when `verbose` a section with every module and the Go
/// release as well.
fn text(verbose: bool) -> String {
    let mut out = String::new();
    if verbose {
        out.push_str("Build info\n----------\n");
    }
    out.extend([MAIN.path, " ", MAIN.version, "\n"]);
    if verbose {
        for module in iter::once(&MAIN).chain(DEPS) {
            line(&mut out, module);
        }
        out.extend(["go: ", GO_VERSION, "\n"]);
    }
    out
}

/// Runs `gopls version` for the command line `chosen`: the build as
/// text, more of it under `-v` or `-vv`, or all of it as JSON under
/// `-json`. gopls ignores the arguments, and so does this.
///
/// gopls takes profiles of itself around every command when a
/// `-profile` flag names a file. Those are profiles of a Go program,
/// so such a flag is refused here.
#[must_use]
pub fn run(chosen: &Run<'_>) -> Exit {
    let profile = |given: &&cli::Assigned<'_>| given.name.starts_with("profile.") && given.is_set();
    if let Some(given) = chosen.flags.iter().find(profile) {
        return cli::not_built(&format!("the flag -{}", given.name));
    }
    let out = if chosen.is_on("json") {
        // Go's `json.MarshalIndent`, which ends without a new line.
        json::to_string_pretty(&build(), "\t")
    } else {
        text(chosen.is_on("v") || chosen.is_on("vv"))
    };
    Exit {
        code: 0,
        out,
        err: String::new(),
    }
}
