//! Whether a test runs on this machine: the checks at the start of
//! upstream's `Test`.

use std::env;
use std::process::Command;

use crate::archive::Test;
use crate::flags::{List, Switch, Text};

/// The minor version of the Go release that the tests are for.
///
/// Upstream compares `-min_go` and `-max_go` with the Go that built its
/// test, and rgopls answers as gopls built with this one.
pub const GO_MINOR: u32 = 27;

/// The whole version of that release.
const GO_VERSION: &str = "go1.27.0";

/// What the runner knows about the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Host {
    /// The minor version of the `go` command.
    pub go_command: u32,
    /// Whether that `go` builds with cgo, which `CGO_ENABLED=0` in the
    /// environment turns off.
    pub cgo: bool,
}

/// The minor version in `go1.N`, with or without a patch version.
fn minor(version: &str) -> Option<u32> {
    let rest = version.trim().strip_prefix("go1.")?;
    let digits = rest.split(|c: char| !c.is_ascii_digit()).next()?;
    digits.parse().ok()
}

impl Host {
    /// Asks the `go` command on `PATH` what it is.
    #[must_use]
    pub fn detect() -> Option<Self> {
        let output = Command::new("go")
            .args(["env", "GOVERSION", "CGO_ENABLED"])
            .output();
        let output = String::from_utf8(output.ok()?.stdout).ok()?;
        let mut lines = output.lines();
        Some(Self {
            go_command: minor(lines.next()?)?,
            cgo: lines.next()? == "1",
        })
    }
}

/// What Go calls the operating system and the processor of this machine.
fn platform() -> [&'static str; 2] {
    let os = match env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let arch = match env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "x86" => "386",
        other => other,
    };
    [os, arch]
}

/// Why the test does not run on `host`, if it does not.
pub fn reason(test: &Test<'_>, host: Host) -> Option<String> {
    if let Some(reason) = &test.skip {
        return Some(reason.clone());
    }
    let flags = &test.flags;
    let [os, arch] = platform();
    if flags.list(List::SkipGoos).any(|skipped| skipped == os) {
        return Some(format!("skipping on {os} due to -skip_goos"));
    }
    if flags.list(List::SkipGoarch).any(|skipped| skipped == arch) {
        return Some(format!("skipping on {arch} due to -skip_goarch"));
    }
    let built = format!("running Go version {GO_VERSION:?} is version 1.{GO_MINOR}");
    let command = format!("go command is version 1.{}", host.go_command);
    let bounds = [
        (Text::MinGo, GO_MINOR, &built, true),
        (Text::MaxGo, GO_MINOR, &built, false),
        (Text::MinGoCommand, host.go_command, &command, true),
        (Text::MaxGoCommand, host.go_command, &command, false),
    ];
    for (flag, have, what, at_least) in bounds {
        let Some(bound) = minor(flags.text(flag)) else {
            continue;
        };
        if at_least && have < bound {
            return Some(format!("{what}, older than required 1.{bound}"));
        }
        if !at_least && have > bound {
            return Some(format!("{what}, newer than maximum 1.{bound}"));
        }
    }
    if flags.is_on(Switch::Cgo) && !host.cgo {
        return Some("skipping due to CGO_ENABLED=0".to_owned());
    }
    None
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::{GO_MINOR, GO_VERSION, Host, minor, platform, reason};
    use crate::Test;

    /// Why a test with the flags `flags` does not run on `host`.
    fn skipped(flags: &str, host: Host) -> Option<String> {
        let content = format!("-- flags --\n{flags}\n-- go.mod --\nmodule example.com\n");
        reason(&Test::load("t.txt", content.as_bytes()).unwrap(), host)
    }

    #[test]
    fn a_test_is_skipped_for_the_platform_and_for_cgo() {
        let [os, arch] = platform();
        let mut host = Host {
            go_command: GO_MINOR,
            cgo: true,
        };
        let on_os = Some(format!("skipping on {os} due to -skip_goos"));
        assert_eq!(skipped(&format!("-skip_goos=plan9,{os}"), host), on_os);
        assert_eq!(
            skipped(&format!("-skip_goos={os} -skip_goarch={arch}"), host),
            on_os
        );
        let on_arch = Some(format!("skipping on {arch} due to -skip_goarch"));
        assert_eq!(skipped(&format!("-skip_goarch={arch}"), host), on_arch);
        assert_eq!(
            skipped(&format!("-skip_goos={arch} -skip_goarch={os}"), host),
            None
        );
        assert_eq!(skipped("-cgo", host), None);
        host.cgo = false;
        assert_eq!(
            skipped("-cgo", host).as_deref(),
            Some("skipping due to CGO_ENABLED=0")
        );
        assert_eq!(skipped("", host), None);
        host.go_command = 20;
        let old = "go command is version 1.20, older than required 1.21";
        assert_eq!(
            skipped("-min_go_command=go1.21", host).as_deref(),
            Some(old)
        );
    }

    #[test]
    fn the_go_command_says_what_it_is() {
        assert_eq!(minor(GO_VERSION), Some(GO_MINOR));
        assert_eq!(minor("go1.24.7\n"), Some(24));
        assert_eq!(minor("go1.27rc1"), Some(27));
        assert_eq!(minor("devel +abc"), None);
        // The gate has a `go` command: a release since modules, with or
        // without cgo.
        let host = Host::detect().unwrap();
        assert!(host.go_command >= 16, "{host:?}");
        let go = Command::new("go")
            .args(["env", "GOOS", "GOARCH"])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8(go.stdout).unwrap(),
            format!("{}\n", platform().join("\n"))
        );
    }
}
