//! gopls's `internal/cmd/integration_test.go`, for the commands that
//! are built: each test runs the binary and reads what it prints.

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::{Command, Output};

    /// The version of gopls that rgopls stands in for.
    const VERSION: &str = "v0.24.0";

    /// Runs the binary with `args` until it ends.
    fn gopls(args: &[&str]) -> Output {
        let binary = env!("CARGO_BIN_EXE_rgopls");
        Command::new(binary).args(args).output().unwrap()
    }

    /// gopls's `TestVersion`. Its middle part sets the version through
    /// a variable that only gopls's test binary reads, and is not here.
    #[test]
    fn version_prints_the_version() {
        let basic = gopls(&["version"]);
        assert_eq!(basic.status.code(), Some(0));
        let printed = String::from_utf8_lossy(&basic.stdout);
        assert!(printed.contains(VERSION), "{printed}");

        let detailed = gopls(&["version", "-json"]);
        assert_eq!(detailed.status.code(), Some(0));
        let build = json::parse(&detailed.stdout).unwrap();
        let version = build.get("Version").and_then(json::Value::as_str);
        assert_eq!(version, Some(VERSION));
    }

    /// Where gopls's `TestProfileFlags` wants a profile, rgopls says
    /// that it takes none and leaves the file alone.
    #[test]
    fn a_profile_flag_is_refused() {
        let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cpu.prof");
        let flag = format!("-profile.cpu={}", file.display());
        let refused = gopls(&[&flag, "version"]);
        assert_eq!(refused.status.code(), Some(1));
        assert_eq!(String::from_utf8_lossy(&refused.stdout), "");
        let said = "rgopls: the flag -profile.cpu is not built yet\n";
        assert_eq!(String::from_utf8_lossy(&refused.stderr), said);
        assert!(!file.exists());
    }
}
