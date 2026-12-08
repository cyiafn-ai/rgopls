//! Keeps tool configuration in one place: the files at the repository root.
//! A nested copy would quietly override the workspace policy for its subtree.

use std::ffi::OsStr;
use std::path::Path;

use super::Violation;
use crate::workspace::Workspace;

/// The name of this check in reports.
const CHECK: &str = "tooling";
/// Configuration files that are only honoured at the repository root.
const ROOT_ONLY: [&str; 6] = [
    "clippy.toml",
    ".clippy.toml",
    "rustfmt.toml",
    ".rustfmt.toml",
    "rust-toolchain.toml",
    "rust-toolchain",
];
/// The directory cargo reads its configuration from.
const CARGO_CONFIG_DIR: &str = ".cargo";
/// Settings in cargo's configuration that could loosen the gate.
const BANNED_CARGO_SETTINGS: [&str; 4] = ["rustflags", "rustdocflags", "rustc-wrapper", "[env]"];

pub fn scan(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for path in workspace.files() {
        let parent = path.parent().unwrap_or_else(|| Path::new(""));
        let in_cargo_config = parent.file_name() == Some(OsStr::new(CARGO_CONFIG_DIR));
        let nested = parent != Path::new("") && parent != Path::new(CARGO_CONFIG_DIR);
        let root_only = ROOT_ONLY
            .iter()
            .any(|name| path.file_name() == Some(OsStr::new(name)));
        if nested && (root_only || in_cargo_config) {
            let message = "tool configuration belongs at the repository root only".to_owned();
            violations.push(Violation::new(path, 1, CHECK, message));
        } else if in_cargo_config {
            violations.extend(cargo_config_violations(path, &workspace.read(path)?));
        }
    }
    Ok(violations)
}

fn cargo_config_violations(path: &Path, text: &str) -> Vec<Violation> {
    let mut violations = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let banned = BANNED_CARGO_SETTINGS
            .iter()
            .find(|setting| line.to_lowercase().contains(*setting));
        if let Some(setting) = banned {
            let message =
                format!("`{setting}` could loosen the gate; cargo config may only define aliases");
            violations.push(Violation::new(path, index + 1, CHECK, message));
        }
    }
    violations
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::cargo_config_violations;
    use crate::checks::testing::lines;

    #[test]
    fn cargo_config_may_not_pass_compiler_flags() {
        let config = "[alias]\nxtask = \"run --package xtask --\"\n[build]\nrustflags = [\"-A\", \"warnings\"]\n[env]\nRUSTFLAGS = \"-Awarnings\"\n";
        assert_eq!(
            lines(&cargo_config_violations(
                Path::new(".cargo/config.toml"),
                config
            )),
            [4, 5, 6]
        );
    }
}
