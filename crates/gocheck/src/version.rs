//! The Go version a file is checked for and what it allows: Go's
//! `version.go`, and the version a `//go:build` line asks for.

use std::cmp::Ordering;

use gosyntax::ast::{Comment, Node, Tree};
use gover::version::{compare, lang};

use crate::checker::Checker;
use crate::code::Code;
use crate::report::{Span, error, span};

/// The newest Go version this checker knows: Go's `go_current`.
pub const CURRENT: &str = "go1.27";

/// The oldest version that a `//go:build` line can ask for: a line
/// that names an older one gets this one, as in Go.
const FILE_FLOOR: &str = "go1.21";

/// A Go version from which the language has a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    /// Type aliases.
    Go1_9,
    /// Underscores in numbers, binary and octal prefixes, signed shift
    /// counts.
    Go1_13,
    /// Interfaces that embed one method twice.
    Go1_14,
    /// The conversion of a slice to a pointer to an array.
    Go1_17,
    /// Type parameters, `any` and `comparable`, and interfaces that
    /// embed what is no interface.
    Go1_18,
    /// The conversion of a slice to an array.
    Go1_20,
    /// `clear`, `min` and `max`.
    Go1_21,
    /// A range over an integer.
    Go1_22,
    /// A range over a function.
    Go1_23,
    /// `new` of a value.
    Go1_26,
    /// A key of a struct literal that names a promoted field.
    Go1_27,
}

impl Since {
    /// Every version that is asked for, in the order of the bits of
    /// [`Lang`].
    const ALL: [Self; 11] = [
        Self::Go1_9,
        Self::Go1_13,
        Self::Go1_14,
        Self::Go1_17,
        Self::Go1_18,
        Self::Go1_20,
        Self::Go1_21,
        Self::Go1_22,
        Self::Go1_23,
        Self::Go1_26,
        Self::Go1_27,
    ];

    /// The version as Go writes it, and its bit in a [`Lang`].
    const fn row(self) -> (&'static str, u16) {
        match self {
            Self::Go1_9 => ("go1.9", 1),
            Self::Go1_13 => ("go1.13", 2),
            Self::Go1_14 => ("go1.14", 32),
            Self::Go1_17 => ("go1.17", 4),
            Self::Go1_18 => ("go1.18", 8),
            Self::Go1_20 => ("go1.20", 16),
            Self::Go1_21 => ("go1.21", 128),
            Self::Go1_22 => ("go1.22", 512),
            Self::Go1_23 => ("go1.23", 1024),
            Self::Go1_26 => ("go1.26", 256),
            Self::Go1_27 => ("go1.27", 64),
        }
    }

    /// The version as Go writes it.
    pub const fn name(self) -> &'static str {
        self.row().0
    }

    /// The bit of the version in a [`Lang`].
    const fn bit(self) -> u16 {
        self.row().1
    }
}

/// Which features the language version of a file has: one bit for each
/// [`Since`], worked out once so that a check costs no comparison of
/// versions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lang(u16);

impl Lang {
    /// What the Go version `version` allows, as Go's `allowVersion`
    /// for each feature: no version at all allows everything.
    pub fn of(version: &str) -> Self {
        let lang = lang(version);
        let allowed =
            |since: &Since| lang.is_empty() || compare(&lang, since.name()) != Ordering::Less;
        let bits = Since::ALL.iter().filter(|since| allowed(since));
        Self(bits.fold(0, |bits, since| bits | since.bit()))
    }

    /// Whether the version has the language of `since`.
    pub const fn allows(self, since: Since) -> bool {
        self.0 & since.bit() != 0
    }
}

/// Whether `version` is a Go version: Go's `asGoVersion(..).isValid`.
pub fn is_version(version: &str) -> bool {
    !lang(version).is_empty()
}

/// Whether the language of `version` is newer than this checker
/// knows.
pub fn too_new(version: &str) -> bool {
    compare(&lang(version), CURRENT) == Ordering::Greater
}

/// The Go version that the `//go:build` lines of a file ask for:
/// Go's `File.GoVersion`.
///
/// Go's parser reads it from each such comment before the first
/// token that is no comment, and the last one that is well formed
/// decides, also when it names no version.
pub fn asked(tree: &Tree, src: &[u8]) -> String {
    let first_token = tree.file().package_pos;
    let top = tree
        .all::<Comment>()
        .iter()
        .take_while(|comment| comment.slash < first_token);
    let mut version = String::new();
    for comment in top {
        let text = comment.text(src);
        if text.starts_with(b"//go:build")
            && let Ok(constraint) = buildconstraint::parse(&text)
        {
            version = constraint.go_version();
        }
    }
    version
}

/// The version a file is checked for: the one of the package, or the
/// one its `//go:build` line asks for, which is never older than
/// Go 1.21.
pub fn of_file(package: &str, asked: &str) -> String {
    let asked = lang(asked);
    if asked.is_empty() {
        package.to_owned()
    } else if compare(&asked, FILE_FLOOR) == Ordering::Less {
        FILE_FLOOR.to_owned()
    } else {
        asked.into_owned()
    }
}

impl Checker<'_> {
    /// Whether the Go version of the file has the language of `since`,
    /// and Go's error at `at` for `what` if not: Go's `verifyVersionf`.
    pub fn verify_version(&mut self, at: Span, since: Since, what: &str) -> bool {
        let allowed = self.env.lang.allows(since);
        if !allowed {
            self.version_error(at, since, what);
        }
        allowed
    }

    /// Go's error at `at` for `what`, which the Go version of the
    /// file does not have before `since`: Go's `versionErrorf`.
    pub fn version_error(&mut self, at: Span, since: Since, what: &str) {
        let msg = format!("{what} requires {} or later", since.name());
        error(self, at, Code::UnsupportedFeature, msg);
    }
}

/// Reports a Go version that is newer than the checker and gives
/// each file its version: the second half of Go's `initFiles`.
pub fn init_versions(check: &mut Checker<'_>) {
    let package = check.conf.go_version;
    if is_version(package) && too_new(package) {
        check.enter(0);
        let lang = lang(package);
        let msg =
            format!("package requires newer Go version {lang} (application built with {CURRENT})");
        error(check, span(check, Node::File), Code::TooNew, msg);
    }
    for file in check.members.clone() {
        check.enter(file);
        let asked = asked(check.tree(), check.src());
        if is_version(&asked)
            && too_new(&asked)
            && let Some(name) = check.tree().file().name
        {
            let lang = lang(&asked);
            let msg =
                format!("file requires newer Go version {lang} (application built with {CURRENT})");
            error(check, span(check, name), Code::TooNew, msg);
        }
        let version = of_file(package, &asked);
        if let Some(lang) = check.langs.get_mut(file) {
            *lang = Lang::of(&version);
        }
        if let Some(info) = check.info.get_mut(file) {
            info.set_version(version);
        }
    }
    // The types were told of files that had no version yet.
    check.told = usize::MAX;
}
