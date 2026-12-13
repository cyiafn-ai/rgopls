//! The full quality gate: static checks first, then formatting, lints, tests
//! and docs through cargo. The git hooks run exactly this.

use crate::checks;
use crate::process::{cargo, path_with_go};
use crate::workspace::Workspace;

/// The cargo invocations of the gate, cheapest first.
const CARGO_STEPS: [&[&str]; 4] = [
    &["fmt", "--all", "--check"],
    &[
        "clippy",
        "--workspace",
        "--all-targets",
        "--all-features",
        "--locked",
        "--",
        "-D",
        "warnings",
    ],
    &[
        "test",
        "--workspace",
        "--all-features",
        "--locked",
        "--quiet",
    ],
    &[
        "doc",
        "--workspace",
        "--no-deps",
        "--document-private-items",
        "--locked",
        "--quiet",
    ],
];

/// Runs the static checks and fails with one line per violation.
pub fn guard(workspace: &Workspace) -> Result<(), String> {
    let violations = checks::run(workspace)?;
    if violations.is_empty() {
        return Ok(());
    }
    let report: Vec<String> = violations.iter().map(ToString::to_string).collect();
    Err(format!(
        "{}\n{} violation(s); see the rules in CLAUDE.md",
        report.join("\n"),
        report.len()
    ))
}

/// Runs everything a commit must pass.
pub fn check(workspace: &Workspace) -> Result<(), String> {
    guard(workspace)?;
    let path = path_with_go()?;
    CARGO_STEPS
        .iter()
        .try_for_each(|args| cargo(workspace.root(), &path, args))
}
