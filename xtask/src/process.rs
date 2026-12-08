//! Running the external tools the gate depends on: cargo and git.

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// Environment variables that could loosen a check from outside the repository.
const SCRUBBED_ENV: [&str; 8] = [
    "CARGO_BUILD_RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "CLIPPY_ARGS",
    "CLIPPY_CONF_DIR",
    "RUSTC_WORKSPACE_WRAPPER",
    "RUSTC_WRAPPER",
    "RUSTDOCFLAGS",
    "RUSTFLAGS",
];

/// Runs cargo in `root` with inherited output; fails unless it exits with success.
pub fn cargo(root: &Path, args: &[&str]) -> Result<(), String> {
    let program = env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut command = Command::new(program);
    for name in SCRUBBED_ENV {
        command.env_remove(name);
    }
    let status = command
        .env("RUSTDOCFLAGS", "-D warnings")
        .current_dir(root)
        .args(args)
        .status()
        .map_err(|error| format!("cannot run cargo: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`cargo {}` failed", args.join(" ")))
    }
}

/// Runs git in `root` and returns what it printed, without the trailing newline.
pub fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let describe = || format!("`git {}`", args.join(" "));
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|error| format!("cannot run {}: {error}", describe()))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{} failed: {}", describe(), reason.trim()));
    }
    let printed = String::from_utf8(output.stdout)
        .map_err(|error| format!("{} printed invalid UTF-8: {error}", describe()))?;
    Ok(printed.trim_end().to_owned())
}
