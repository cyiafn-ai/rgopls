//! The order of Go versions: Go's `internal/gover`.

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
pub fn compare(one: &str, other: &str) -> Ordering {
    let (one, other) = (parse(one), parse(other));
    cmp_int(one.major, other.major)
        .then_with(|| cmp_int(one.minor, other.minor))
        .then_with(|| cmp_int(one.patch, other.patch))
        .then_with(|| one.kind.cmp(other.kind))
        .then_with(|| cmp_int(one.pre, other.pre))
}

/// Go's `gover.FromToolchain`: the version of a toolchain name such as
/// `go1.21.3` or `go1.21.3-custom`, or nothing for a name that has none.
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

#[cfg(test)]
mod tests {
    use std::cmp::Ordering::{Equal, Greater, Less};

    use super::{compare, from_toolchain};

    #[test]
    fn versions_sort_as_go_sorts_them() {
        // The table of Go's own test of `Compare`.
        for (one, other, wanted) in [
            ("", "", Equal),
            ("x", "x", Equal),
            ("", "x", Equal),
            ("1", "1.1", Less),
            ("1.5", "1.6", Less),
            ("1.5", "1.10", Less),
            ("1.6", "1.6.1", Less),
            ("1.19", "1.19.0", Equal),
            ("1.19rc1", "1.19", Less),
            ("1.20", "1.20.0", Equal),
            ("1.20rc1", "1.20", Less),
            ("1.21", "1.21.0", Less),
            ("1.21", "1.21rc1", Less),
            ("1.21rc1", "1.21.0", Less),
            ("1.6", "1.19", Less),
            ("1.19", "1.19.1", Less),
            ("1.19rc1", "1.19", Less),
            ("1.19rc1", "1.19.1", Less),
            ("1.19rc1", "1.19rc2", Less),
            ("1.19.0", "1.19.1", Less),
            ("1.19rc1", "1.19.0", Less),
            ("1.19alpha3", "1.19beta2", Less),
            ("1.19beta2", "1.19rc1", Less),
            ("1.1", "1.99999999999999998", Less),
            ("1.99999999999999998", "1.99999999999999999", Less),
        ] {
            assert_eq!(compare(one, other), wanted, "{one} and {other}");
            assert_eq!(compare(other, one), wanted.reverse(), "{other} and {one}");
        }
        assert_eq!(compare("1.27.1", "1.27.0"), Greater, "a later patch");
        // What is no version sorts as the empty text does.
        assert_eq!(compare("1.21rc2", "1.21rc10"), Less, "a number, not text");
        for bad in ["1.21RC1", "1.21rC1", "1.21.x", "1.21rc1x"] {
            assert_eq!(compare(bad, ""), Equal, "{bad}");
        }
    }

    #[test]
    fn a_toolchain_name_gives_its_version() {
        for (name, wanted) in [
            ("go1.2.3", "1.2.3"),
            ("1.2.3", ""),
            ("go1.2.3+bigcorp", ""),
            ("go1.2.3-bigcorp", "1.2.3"),
            ("go1.2.3-bigcorp more text", "1.2.3"),
            ("gccgo-go1.23rc4", ""),
            ("gccgo-go1.23rc4-bigdwarf", ""),
            ("default", ""),
        ] {
            assert_eq!(from_toolchain(name), wanted, "{name}");
        }
    }
}
