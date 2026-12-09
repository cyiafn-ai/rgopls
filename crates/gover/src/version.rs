//! Go's `go/version`: versions written with `go` in front, as a
//! toolchain name such as `go1.21.3` and as the `GoVersion` of a type
//! check.

use std::borrow::Cow;
use std::cmp::Ordering;

/// The version in the name `text` without the `go` in front and
/// without what follows a dash, or nothing for a name that does not
/// start with `go`.
fn strip_go(text: &str) -> &str {
    let name = text.split_once('-').map_or(text, |(name, _)| name);
    name.strip_prefix("go").unwrap_or_default()
}

/// Go's `version.Lang`: the language version of a toolchain name,
/// `go1.21` for `go1.21.3` and for `go1.21rc2`, or nothing for a name
/// that is no version.
///
/// The answer is a part of `text` but where Go completes the version:
/// `go222` gives `go222.0`.
#[must_use]
pub fn lang(text: &str) -> Cow<'_, str> {
    let lang = crate::lang(strip_go(text));
    if lang.is_empty() {
        return Cow::Borrowed("");
    }
    match text.get(..2 + lang.len()) {
        Some(written) if written.ends_with(&*lang) => Cow::Borrowed(written),
        Some(_) | None => Cow::Owned(format!("go{lang}")),
    }
}

/// Go's `version.Compare`: the order of two toolchain names. A name
/// that is no version sorts before every version.
#[must_use]
pub fn compare(one: &str, other: &str) -> Ordering {
    crate::compare(strip_go(one), strip_go(other))
}

/// Go's `version.IsValid`: whether `text` names a version.
#[must_use]
pub fn is_valid(text: &str) -> bool {
    crate::is_valid(strip_go(text))
}
