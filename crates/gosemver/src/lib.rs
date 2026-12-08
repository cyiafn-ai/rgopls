//! Semantic versions as the Go tools read and order them: a port of
//! `golang.org/x/mod/semver`.
//!
//! A version is `vMAJOR[.MINOR[.PATCH[-PRERELEASE][+BUILD]]]`. The leading
//! `v` is required, and `v1` and `v1.2` are short for `v1.0.0` and `v1.2.0`.
//! Like the Go package, the functions take any string and answer with the
//! empty string, or order it first, when it is not a version.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::cmp::Ordering;

/// The parts of a valid version.
struct Parsed<'v> {
    major: &'v str,
    minor: &'v str,
    patch: &'v str,
    /// What the version leaves out: `.0.0` after `v1`, `.0` after `v1.2`.
    short: &'static str,
    /// The prerelease with its `-`, or nothing.
    prerelease: &'v str,
    /// The build with its `+`, or nothing.
    build: &'v str,
}

impl<'v> Parsed<'v> {
    fn new(version: &'v str) -> Option<Self> {
        let (major, rest) = number(version.strip_prefix('v')?)?;
        let mut parsed = Self {
            major,
            minor: "0",
            patch: "0",
            short: ".0.0",
            prerelease: "",
            build: "",
        };
        if rest.is_empty() {
            return Some(parsed);
        }
        let (minor, rest) = number(rest.strip_prefix('.')?)?;
        (parsed.minor, parsed.short) = (minor, ".0");
        if rest.is_empty() {
            return Some(parsed);
        }
        let (patch, rest) = number(rest.strip_prefix('.')?)?;
        (parsed.patch, parsed.short) = (patch, "");
        let plus = rest.find('+').unwrap_or(rest.len());
        (parsed.prerelease, parsed.build) = rest.split_at_checked(plus)?;
        let valid = tail(parsed.prerelease, '-', numbered) && tail(parsed.build, '+', named);
        valid.then_some(parsed)
    }
}

/// Whether `text` is empty, or `mark` and then names with dots between
/// them that all pass `check`.
fn tail(text: &str, mark: char, check: fn(&str) -> bool) -> bool {
    let names = text.strip_prefix(mark);
    text.is_empty() || names.is_some_and(|names| names.split('.').all(check))
}

/// Splits `text` after the number it begins with. A number is digits with
/// no leading zero.
fn number(text: &str) -> Option<(&str, &str)> {
    let len = text.bytes().take_while(u8::is_ascii_digit).count();
    let (digits, rest) = text.split_at_checked(len)?;
    let plain = len == 1 || (len > 1 && !digits.starts_with('0'));
    plain.then_some((digits, rest))
}

/// Whether `name` is a build identifier: letters, digits and hyphens.
fn named(name: &str) -> bool {
    let letter = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    !name.is_empty() && name.bytes().all(letter)
}

/// Whether `name` is a prerelease identifier: a build identifier that is
/// not a number with a leading zero.
fn numbered(name: &str) -> bool {
    let padded = name.len() > 1 && name.starts_with('0') && is_number(name);
    named(name) && !padded
}

fn is_number(name: &str) -> bool {
    name.bytes().all(|byte| byte.is_ascii_digit())
}

/// Whether `version` is a valid semantic version.
#[must_use]
pub fn is_valid(version: &str) -> bool {
    Parsed::new(version).is_some()
}

/// `version` in full and without its build: `v1.2` is `v1.2.0`, and
/// `v1.2.3+meta` is `v1.2.3`. Empty if `version` is not valid.
#[must_use]
pub fn canonical(version: &str) -> Cow<'_, str> {
    let Some(parsed) = Parsed::new(version) else {
        return Cow::Borrowed("");
    };
    if parsed.short.is_empty() {
        let kept = version.len() - parsed.build.len();
        return Cow::Borrowed(version.get(..kept).unwrap_or_default());
    }
    Cow::Owned([version, parsed.short].concat())
}

/// The major version with its `v`: `v2` for `v2.1.0`. Empty if `version`
/// is not valid.
#[must_use]
pub fn major(version: &str) -> &str {
    let len = Parsed::new(version).map_or(0, |parsed| 1 + parsed.major.len());
    version.get(..len).unwrap_or_default()
}

/// The major and minor version: `v2.1` for `v2.1.0`, and `v2.0` for `v2`.
/// Empty if `version` is not valid.
#[must_use]
pub fn major_minor(version: &str) -> Cow<'_, str> {
    let Some(parsed) = Parsed::new(version) else {
        return Cow::Borrowed("");
    };
    if parsed.short == ".0.0" {
        return Cow::Owned([version, ".0"].concat());
    }
    let len = 2 + parsed.major.len() + parsed.minor.len();
    Cow::Borrowed(version.get(..len).unwrap_or_default())
}

/// The prerelease with its `-`: `-pre` for `v2.1.0-pre+meta`. Empty if
/// there is none or `version` is not valid.
#[must_use]
pub fn prerelease(version: &str) -> &str {
    Parsed::new(version).map_or("", |parsed| parsed.prerelease)
}

/// The build with its `+`: `+meta` for `v2.1.0+meta`. Empty if there is
/// none or `version` is not valid.
#[must_use]
pub fn build(version: &str) -> &str {
    Parsed::new(version).map_or("", |parsed| parsed.build)
}

/// The order of two versions by precedence.
///
/// The build does not count, a prerelease comes before its release, and a
/// string that is not a version comes before every version and is equal to
/// any other such string.
#[must_use]
pub fn compare(one: &str, other: &str) -> Ordering {
    let (one, other) = match (Parsed::new(one), Parsed::new(other)) {
        (None, None) => return Ordering::Equal,
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (Some(one), Some(other)) => (one, other),
    };
    numbers(one.major, other.major)
        .then_with(|| numbers(one.minor, other.minor))
        .then_with(|| numbers(one.patch, other.patch))
        .then_with(|| prereleases(one.prerelease, other.prerelease))
}

/// The order of two numbers written without leading zeros.
fn numbers(one: &str, other: &str) -> Ordering {
    one.len().cmp(&other.len()).then_with(|| one.cmp(other))
}

/// The order of two prereleases, each empty or with its `-`. A release,
/// which has none, comes after every prerelease.
fn prereleases(one: &str, other: &str) -> Ordering {
    if one.is_empty() || other.is_empty() {
        return one.is_empty().cmp(&other.is_empty());
    }
    let mut names = one.get(1..).unwrap_or_default().split('.');
    let mut others = other.get(1..).unwrap_or_default().split('.');
    loop {
        let order = match (names.next(), others.next()) {
            (None, None) => return Ordering::Equal,
            // Of two that begin alike, the one with fewer names is first.
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(name), Some(other)) => identifiers(name, other),
        };
        if order.is_ne() {
            return order;
        }
    }
}

/// The order of two prerelease identifiers: numbers by value and before
/// names, names as text.
fn identifiers(one: &str, other: &str) -> Ordering {
    match (is_number(one), is_number(other)) {
        (true, true) => numbers(one, other),
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => one.cmp(other),
    }
}

/// The later of two versions in canonical form. Empty if neither is valid.
#[must_use]
pub fn max<'v>(one: &'v str, other: &'v str) -> Cow<'v, str> {
    if compare(one, other).is_gt() {
        canonical(one)
    } else {
        canonical(other)
    }
}

/// Sorts versions by [`compare`], and versions that compare equal as text,
/// so that the result does not depend on the order they came in.
pub fn sort<S: AsRef<str>>(versions: &mut [S]) {
    versions.sort_by(|one, other| {
        let (one, other) = (one.as_ref(), other.as_ref());
        compare(one, other).then_with(|| one.cmp(other))
    });
}
