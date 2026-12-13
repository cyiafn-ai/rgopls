//! Running the external tools the gate depends on: cargo and git.

use std::env;
use std::ffi::{OsStr, OsString};
use std::iter;
use std::path::Path;
use std::process::Command;

/// The Go release that the expected output of gopls's marker tests is
/// for. The `go` command on `PATH` fetches it once per machine.
const GO_TOOLCHAIN: &str = "go1.27.0";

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

/// The search path `old` with the commands of the Go release at
/// `goroot` before all others.
fn with_go_first(goroot: &str, old: &OsStr) -> Result<OsString, String> {
    let bin = Path::new(goroot.trim_end()).join("bin");
    env::join_paths(iter::once(bin).chain(env::split_paths(old)))
        .map_err(|error| format!("cannot put Go first in PATH: {error}"))
}

/// The `PATH` for the gate: the one it was started with, behind the
/// `go` command of [`GO_TOOLCHAIN`].
///
/// The tests that run rgopls on gopls's marker tests start `go`, and
/// their editor tells the server not to switch releases, so the
/// release has to be the first on `PATH`. The `go` command that is
/// installed says where that release is, and downloads it first when
/// the machine does not have it.
pub fn path_with_go() -> Result<OsString, String> {
    let failed = |why: &str| format!("cannot find {GO_TOOLCHAIN} with the `go` command: {why}");
    let output = Command::new("go")
        .env("GOTOOLCHAIN", GO_TOOLCHAIN)
        .args(["env", "GOROOT"])
        .output()
        .map_err(|error| failed(&error.to_string()))?;
    if !output.status.success() {
        return Err(failed(String::from_utf8_lossy(&output.stderr).trim()));
    }
    let goroot = String::from_utf8(output.stdout).map_err(|error| failed(&error.to_string()))?;
    with_go_first(&goroot, &env::var_os("PATH").unwrap_or_default())
}

/// Runs cargo in `root` with the search path `path` and inherited
/// output; fails unless it exits with success.
pub fn cargo(root: &Path, path: &OsStr, args: &[&str]) -> Result<(), String> {
    let program = env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut command = Command::new(program);
    for name in SCRUBBED_ENV {
        command.env_remove(name);
    }
    let status = command
        .env("RUSTDOCFLAGS", "-D warnings")
        .env("PATH", path)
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

#[cfg(test)]
mod tests {
    use std::env;
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use super::with_go_first;

    #[test]
    fn the_go_release_comes_before_the_rest_of_the_path() {
        // `go env GOROOT` ends its answer with a line feed.
        let path = with_go_first("/cache/go1.27.0\n", OsStr::new("/usr/bin:/bin")).unwrap();
        let dirs: Vec<PathBuf> = env::split_paths(&path).collect();
        let want = ["/cache/go1.27.0/bin", "/usr/bin", "/bin"].map(PathBuf::from);
        assert_eq!(dirs, want);
    }
}
