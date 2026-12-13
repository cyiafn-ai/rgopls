//! The Go version a package is checked at: gopls's `validGoVersion`
//! and what its `typesConfig` makes of the module's version.

use gover::version;

use crate::metadata::Package;

/// The oldest Go release whose language a package may ask for by the
/// version of its module: the one gopls v0.24.0 is built with.
const BUILT_WITH: &str = "go1.27";

/// Whether `version` is a Go version as gopls takes one from a module
/// for the checker: `go1`, `go1.2` or `go1.2.3` without leading
/// zeros, and no newer than gopls's own Go. Its `validGoVersion`.
fn valid_go_version(version: &str) -> bool {
    let Some(numbers) = version.strip_prefix("go") else {
        return false;
    };
    let number = |text: &str, zero: bool| {
        let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        digits && (!text.starts_with('0') || (zero && text == "0"))
    };
    let mut parts = numbers.split('.');
    let major = parts.next().is_some_and(|major| number(major, false));
    let rest: Vec<&str> = parts.collect();
    let well_formed = major && rest.len() <= 2 && rest.iter().all(|part| number(part, true));
    well_formed && version::compare(BUILT_WITH, &version::lang(version)).is_ge()
}

/// The Go version `package` is checked at: that of its module, or
/// else that of the `go` command of the view, whose release has the
/// number `release`. Nothing, the newest, for a version gopls does
/// not take.
pub fn go_version(package: &Package, release: i64) -> String {
    let named = package.module.as_ref().map(|module| &*module.go_version);
    let version = match named {
        Some(version) if !version.is_empty() => format!("go{version}"),
        Some(_) | None => format!("go1.{release}"),
    };
    if valid_go_version(&version) {
        version
    } else {
        String::new()
    }
}
