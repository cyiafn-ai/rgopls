//! What rgopls says it is: the build of gopls that it stands in for.
//!
//! Editors read this. vscode-go takes `Main.Version` and `GoVersion` to
//! decide which settings the server knows and whether to offer an
//! update, so the answer is that of gopls v0.24.0, module for module.

use std::env::consts::{ARCH, OS};

use super::table::{DEPS, GO_VERSION, MAIN, Module};

/// The name Go has for the processor that Rust calls `arch`, then the
/// key and the value of the build setting for the level of that
/// processor a Go build targets by default. The key is empty for a
/// processor without one.
fn processor(arch: &str) -> [&str; 3] {
    match arch {
        "x86_64" => ["amd64", "GOAMD64", "v1"],
        "aarch64" => ["arm64", "GOARM64", "v8.0"],
        "x86" => ["386", "GO386", "sse2"],
        other => [other, "", ""],
    }
}

/// Appends `{"Path":..,"Version":..,"Sum":..}`.
fn module(out: &mut String, module: &Module) {
    out.push_str("{\"Path\":");
    json::write_str(out, module.path);
    out.push_str(",\"Version\":");
    json::write_str(out, module.version);
    out.push_str(",\"Sum\":");
    json::write_str(out, module.sum);
    out.push('}');
}

/// Appends one build setting. Go leaves out a value that is empty.
fn setting(out: &mut String, key: &str, value: &str) {
    out.push_str("{\"Key\":");
    json::write_str(out, key);
    if !value.is_empty() {
        out.push_str(",\"Value\":");
        json::write_str(out, value);
    }
    out.push('}');
}

/// The JSON of gopls's `debug.VersionInfo` for a build of gopls v0.24.0
/// with Go's defaults, for the processor and the system that Rust calls
/// `arch` and `os`.
fn info_for(arch: &str, os: &str) -> String {
    let mut out = String::with_capacity(4096);
    out.push_str("{\"GoVersion\":");
    json::write_str(&mut out, GO_VERSION);
    out.push_str(",\"Path\":");
    json::write_str(&mut out, MAIN.path);
    out.push_str(",\"Main\":");
    module(&mut out, &MAIN);
    out.push_str(",\"Deps\":[");
    for (at, dep) in DEPS.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        module(&mut out, dep);
    }
    out.push_str("],\"Settings\":[");
    let [goarch, level, default] = processor(arch);
    let level = (!level.is_empty()).then_some([level, default]);
    let goos = if os == "macos" { "darwin" } else { os };
    let fixed = [
        ["-buildmode", "exe"],
        ["-compiler", "gc"],
        ["CGO_ENABLED", "1"],
    ];
    let flags = ["CGO_CFLAGS", "CGO_CPPFLAGS", "CGO_CXXFLAGS", "CGO_LDFLAGS"].map(|key| [key, ""]);
    let target = [["GOARCH", goarch], ["GOOS", goos]];
    let settings = fixed.iter().chain(&flags).chain(&target).chain(&level);
    for (at, [key, value]) in settings.enumerate() {
        if at > 0 {
            out.push(',');
        }
        setting(&mut out, key, value);
    }
    out.push_str("],\"Version\":");
    json::write_str(&mut out, MAIN.version);
    out.push('}');
    out
}

/// The JSON of gopls's `debug.VersionInfo`, which is the version in the
/// `serverInfo` of an `initialize` result.
#[must_use]
pub fn info() -> String {
    info_for(ARCH, OS)
}

#[cfg(test)]
mod tests {
    use super::info_for;

    /// The settings in what `info_for` returns.
    fn settings(arch: &str, os: &str) -> String {
        let info = info_for(arch, os);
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
