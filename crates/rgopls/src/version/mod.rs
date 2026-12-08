//! What rgopls says it is: the build of gopls that it stands in for.
//!
//! Editors read this. vscode-go runs `gopls version -json` and takes
//! `Main.Version` and `GoVersion` to decide which settings the server
//! knows and whether to offer an update, so the answer is that of gopls
//! v0.24.0, module for module.

mod command;
mod modules;

use std::env::consts::{ARCH, OS};

use json::Value;

pub use command::run;
use modules::{DEPS, GO_VERSION, MAIN};

use crate::platform;

/// One Go module of a build.
#[derive(Clone, Copy, Debug)]
pub struct Module {
    /// The module path.
    pub path: &'static str,
    /// The version.
    pub version: &'static str,
    /// The checksum of `go.sum`.
    pub sum: &'static str,
}

/// The name Go has for the processor that Rust calls `arch`, then the
/// key and the value of the build setting for the level of that
/// processor a Go build targets by default. The key is empty for a
/// processor without one.
fn processor(arch: &'static str) -> [&'static str; 3] {
    let goarch = platform::goarch(arch);
    match goarch {
        "amd64" => [goarch, "GOAMD64", "v1"],
        "arm64" => [goarch, "GOARM64", "v8.0"],
        "386" => [goarch, "GO386", "sse2"],
        other => [other, "", ""],
    }
}

/// `module` as Go's `debug.Module` is written.
fn module(module: &Module) -> Value<'static> {
    let Module { path, version, sum } = *module;
    [
        ("Path", path.into()),
        ("Version", version.into()),
        ("Sum", sum.into()),
    ]
    .into()
}

/// One build setting. Go leaves out a value that is empty.
fn setting([key, value]: [&'static str; 2]) -> Value<'static> {
    if value.is_empty() {
        [("Key", key.into())].into()
    } else {
        [("Key", key.into()), ("Value", value.into())].into()
    }
}

/// gopls's `debug.VersionInfo` for a build of gopls v0.24.0 with Go's
/// defaults, for the processor and the system that Rust calls `arch`
/// and `os`.
fn info_for(arch: &'static str, os: &'static str) -> Value<'static> {
    let [goarch, level, default] = processor(arch);
    let level = (!level.is_empty()).then_some([level, default]);
    let goos = platform::goos(os);
    let fixed = [
        ["-buildmode", "exe"],
        ["-compiler", "gc"],
        ["CGO_ENABLED", "1"],
    ];
    let flags = ["CGO_CFLAGS", "CGO_CPPFLAGS", "CGO_CXXFLAGS", "CGO_LDFLAGS"].map(|key| [key, ""]);
    let target = [["GOARCH", goarch], ["GOOS", goos]];
    let settings = fixed.into_iter().chain(flags).chain(target).chain(level);
    [
        ("GoVersion", GO_VERSION.into()),
        ("Path", MAIN.path.into()),
        ("Main", module(&MAIN)),
        ("Deps", DEPS.iter().map(module).collect::<Vec<_>>().into()),
        ("Settings", settings.map(setting).collect::<Vec<_>>().into()),
        ("Version", MAIN.version.into()),
    ]
    .into()
}

/// gopls's `debug.VersionInfo` for this build.
fn build() -> Value<'static> {
    info_for(ARCH, OS)
}

/// The JSON of gopls's `debug.VersionInfo`, which is the version in the
/// `serverInfo` of an `initialize` result.
#[must_use]
pub fn info() -> String {
    json::to_string(&build())
}

#[cfg(test)]
mod tests {
    use super::info_for;

    /// The settings in what `info_for` returns.
    fn settings(arch: &'static str, os: &'static str) -> String {
        let info = json::to_string(&info_for(arch, os));
        let (_, settings) = info.split_once("\"Settings\":").unwrap();
        settings.to_owned()
    }

    #[test]
    fn the_settings_name_the_target_as_go_does() {
        let common = concat!(
            r#"[{"Key":"-buildmode","Value":"exe"},{"Key":"-compiler","Value":"gc"},"#,
            r#"{"Key":"CGO_ENABLED","Value":"1"},{"Key":"CGO_CFLAGS"},{"Key":"CGO_CPPFLAGS"},"#,
            r#"{"Key":"CGO_CXXFLAGS"},{"Key":"CGO_LDFLAGS"},"#,
        );
        let cases = [
            (
                ["x86_64", "linux"],
                r#"{"Key":"GOARCH","Value":"amd64"},{"Key":"GOOS","Value":"linux"},{"Key":"GOAMD64","Value":"v1"}]"#,
            ),
            (
                ["aarch64", "macos"],
                r#"{"Key":"GOARCH","Value":"arm64"},{"Key":"GOOS","Value":"darwin"},{"Key":"GOARM64","Value":"v8.0"}]"#,
            ),
            (
                ["x86", "windows"],
                r#"{"Key":"GOARCH","Value":"386"},{"Key":"GOOS","Value":"windows"},{"Key":"GO386","Value":"sse2"}]"#,
            ),
            (
                ["s390x", "linux"],
                r#"{"Key":"GOARCH","Value":"s390x"},{"Key":"GOOS","Value":"linux"}]"#,
            ),
        ];
        for ([arch, os], target) in cases {
            let want = format!("{common}{target},\"Version\":\"v0.24.0\"}}");
            assert_eq!(settings(arch, os), want, "{arch} {os}");
        }
    }
}
