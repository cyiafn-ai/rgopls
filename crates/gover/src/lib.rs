//! Go versions: how Go's `internal/gover` reads and orders versions
//! such as `1.21.3`, and in [`version`] how `go/version` does the same
//! for names such as `go1.21.3`.

pub mod version;

use std::borrow::Cow;
use std::cmp::Ordering;

/// A Go version in its parts. The numbers are kept as written, because Go
/// compares them as decimal texts of any length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Version<'a> {
    /// The major version.
    major: &'a str,
    /// The minor version.
    minor: &'a str,
    /// The patch version. It is empty for a language version from 1.21
    /// on, which sorts before the first release of it.
    patch: &'a str,
    /// `alpha`, `beta` or `rc` of a version before a release.
    kind: &'a str,
    /// The number after the kind.
    pre: &'a str,
}

/// Splits a decimal number without a leading zero off the start of
/// `text`.
fn cut_int(text: &str) -> Option<(&str, &str)> {
    let end = text
        .find(|ch: char| !ch.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, rest) = text.split_at_checked(end)?;
    if number.is_empty() || (number.len() > 1 && number.starts_with('0')) {
        return None;
    }
    Some((number, rest))
}

/// Compares two decimal numbers as Go's `CmpInt` does: the longer one is
/// the greater.
fn cmp_int(one: &str, other: &str) -> Ordering {
    one.len().cmp(&other.len()).then_with(|| one.cmp(other))
}

/// What comes after the minor version: a patch version or the kind and
/// number of a version before a release.
fn parse_tail<'a>(mut version: Version<'a>, rest: &'a str) -> Option<Version<'a>> {
    if let Some(patch) = rest.strip_prefix('.') {
        let (number, after) = cut_int(patch)?;
        version.patch = number;
        return after.is_empty().then_some(version);
    }
    let letters = rest
        .find(|ch: char| ch.is_ascii_digit())
        .unwrap_or(rest.len());
    let (kind, number) = rest.split_at_checked(letters)?;
    if kind.is_empty() || !kind.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return None;
    }
    version.kind = kind;
    if number.is_empty() {
        return Some(version);
    }
    let (pre, after) = cut_int(number)?;
    version.pre = pre;
    after.is_empty().then_some(version)
}

/// Go's `gover.Parse`. A text that is no version is the zero version.
fn parse(text: &str) -> Version<'_> {
    let parsed = || {
        let (major, rest) = cut_int(text)?;
        let mut version = Version {
            major,
            ..Version::default()
        };
        if rest.is_empty() {
            version.minor = "0";
            version.patch = "0";
            return Some(version);
        }
        let (minor, rest) = cut_int(rest.strip_prefix('.')?)?;
        version.minor = minor;
        if rest.is_empty() {
            if cmp_int(minor, "21") == Ordering::Less {
                version.patch = "0";
            }
            return Some(version);
        }
        parse_tail(version, rest)
    };
    parsed().unwrap_or_default()
}

/// Go's `gover.Compare` of two versions without the `go` in front, such
/// as `1.21`, `1.21.3` and `1.22rc1`.
#[must_use]
pub fn compare(one: &str, other: &str) -> Ordering {
    let (one, other) = (parse(one), parse(other));
    cmp_int(one.major, other.major)
        .then_with(|| cmp_int(one.minor, other.minor))
        .then_with(|| cmp_int(one.patch, other.patch))
        .then_with(|| one.kind.cmp(other.kind))
        .then_with(|| cmp_int(one.pre, other.pre))
}

/// Go's `gover.Lang`: the language version of a version, `1.2` for
/// `1.2.3` and for `1.2rc3`, or nothing for what is no version.
///
/// The answer is a part of `text` but for a major version other than 1
/// without a minor one, which gets `.0`.
#[must_use]
pub fn lang(text: &str) -> Cow<'_, str> {
    let version = parse(text);
    if version.minor.is_empty() || (version.major == "1" && version.minor == "0") {
        return Cow::Borrowed(version.major);
    }
    let len = version.major.len() + 1 + version.minor.len();
    match text.get(..len) {
        Some(written) if written.ends_with(version.minor) => Cow::Borrowed(written),
        Some(_) | None => Cow::Owned(format!("{}.{}", version.major, version.minor)),
    }
}

/// Go's `gover.IsValid`: whether `text` is a version.
#[must_use]
pub fn is_valid(text: &str) -> bool {
    parse(text) != Version::default()
}

/// Go's `gover.FromToolchain`: the version of a toolchain name such as
/// `go1.21.3` or `go1.21.3-custom`, or nothing for a name that has none.
#[must_use]
pub fn from_toolchain(name: &str) -> &str {
    if name.contains(['\\', '/']) {
        return "";
    }
    let Some(version) = name.strip_prefix("go") else {
        return "";
    };
    let version = version
        .split_once([' ', '\t', '-'])
        .map_or(version, |(before, _)| before);
    if parse(version) == Version::default() {
        ""
    } else {
        version
    }
}

/// Go's `gover.ModCompare`: the order of two versions of the module
/// `path`.
///
/// The versions of `go` and `toolchain`, which stand for the Go that a
/// module asks for, are Go versions, and all others are semantic
/// versions.
#[must_use]
pub fn mod_compare(path: &str, one: &str, other: &str) -> Ordering {
    let of_toolchain = |name| {
        if parse(name) == Version::default() {
            from_toolchain(name)
        } else {
            name
        }
    };
    match path {
        "go" => compare(one, other),
        "toolchain" => compare(of_toolchain(one), of_toolchain(other)),
        _ => gosemver::compare(one, other),
    }
}

/// Go's `gover.IsToolchain`: whether `path` stands for the Go that a
/// module asks for and is no module.
#[must_use]
pub fn is_toolchain(path: &str) -> bool {
    matches!(path, "go" | "toolchain")
}

/// Go's `gover.GoModLookup`: what the first line of a `go.mod` or
/// `go.work` file that starts with the word `key` says, read without
/// parsing the file, or nothing.
#[must_use]
pub fn lookup(go_mod: &[u8], key: &str) -> String {
    let mut lines = go_mod.split(|&byte| byte == b'\n');
    let found = lines.find_map(|line| {
        let line = String::from_utf8_lossy(line);
        let rest = line.trim().strip_prefix(key)?;
        if !rest.starts_with([' ', '\t']) {
            return None;
        }
        let value = rest.split_once("//").map_or(rest, |(value, _)| value);
        Some(value.trim().to_owned())
    });
    found.unwrap_or_default()
}

#[cfg(test)]
mod tests;
