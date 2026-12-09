//! Module paths and versions together: the parts of Go's
//! `golang.org/x/mod/module` that reading directives needs.

use std::borrow::Cow;
use std::fmt;

use gosyntax::literal::quote_bytes;

/// A version that cannot be used, as Go's `module.InvalidVersionError`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidVersion {
    /// The version as the file has it.
    pub version: Box<[u8]>,
    /// Why it cannot be used, in Go's words.
    pub reason: Box<str>,
}

impl fmt::Display for InvalidVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { version, reason } = self;
        write!(f, "version {} invalid: {reason}", quote_bytes(version))
    }
}

/// `version` in full, as Go's `module.CanonicalVersion`: what
/// [`gosemver::canonical`] gives, and the `+incompatible` build kept.
/// Empty when `version` is not one.
pub fn canonical_version(version: &str) -> Cow<'_, str> {
    const BUILD: &str = "+incompatible";
    let full = gosemver::canonical(version);
    // The suffix is tested first because few versions have it, and that
    // is far cheaper than reading the version again for its build.
    if version.ends_with(BUILD) && gosemver::build(version) == BUILD {
        Cow::Owned([&*full, BUILD].concat())
    } else {
        full
    }
}

/// The major version at the end of a module path, as Go's
/// `module.SplitPathVersion` splits it off.
///
/// That is `/v2` of `x.y/z/v2`, `.v2` of `gopkg.in/z.v2`, and nothing
/// for a path without one. `None` when the path ends in what looks like
/// one and is not, such as `/v1` or `/v2.1`.
#[must_use]
pub fn path_major(path: &[u8]) -> Option<&str> {
    if path.starts_with(b"gopkg.in/") {
        return gopkg_major(path);
    }
    let numbered = |&&byte: &&u8| byte.is_ascii_digit() || byte == b'.';
    let tail = path.iter().rev().take_while(numbered).count();
    let (head, number) = path.split_at_checked(path.len() - tail)?;
    if tail == 0 || !head.ends_with(b"/v") {
        return Some("");
    }
    let odd = number.contains(&b'.') || number.starts_with(b"0") || number == b"1";
    let major = path.get(head.len() - 2..)?;
    (!odd).then(|| str::from_utf8(major).ok()).flatten()
}

/// The major version of a `gopkg.in` path, which must have one: `.v2`,
/// or `.v2-unstable`.
fn gopkg_major(path: &[u8]) -> Option<&str> {
    let stable = path.strip_suffix(b"-unstable").unwrap_or(path);
    let digits = stable.iter().rev().take_while(|byte| byte.is_ascii_digit());
    let head = stable.get(..stable.len() - digits.count())?;
    if !head.ends_with(b".v") {
        return None;
    }
    let major = path.get(head.len() - 2..)?;
    let odd = major.len() <= 2 || (major.get(2) == Some(&b'0') && major != b".v0");
    (!odd).then(|| str::from_utf8(major).ok()).flatten()
}

/// Checks that `version` has the major version that the end of its module
/// path asks for, as Go's `module.CheckPathMajor`.
///
/// Both arguments come from this module, which the check relies on.
/// `version` is in full, as [`canonical_version`] returns it, so its
/// major version is what is before the first dot. `path_major` is what
/// [`path_major()`] found, so only a `gopkg.in` one can end in
/// `-unstable`.
pub fn check_path_major(version: &str, path_major: &str) -> Result<(), InvalidVersion> {
    let unstable = path_major.strip_suffix("-unstable");
    let path_major = unstable.unwrap_or(path_major);
    if version.starts_with("v0.0.0-") && path_major == ".v1" {
        return Ok(());
    }
    let major = version.split('.').next().unwrap_or_default();
    let wanted = if path_major.is_empty() {
        if matches!(major, "v0" | "v1") || version.ends_with("+incompatible") {
            return Ok(());
        }
        "v0 or v1"
    } else {
        path_major.get(1..).unwrap_or_default()
    };
    if major == wanted {
        return Ok(());
    }
    Err(InvalidVersion {
        version: version.as_bytes().into(),
        reason: format!("should be {wanted}, not {major}").into(),
    })
}
