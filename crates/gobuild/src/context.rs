//! What a build is for, and which tags and file names that selects.

use buildconstraint::Expr;

use super::header::{Header, Unmatched, Unread, head};
use super::list::Kind;
use super::syslist::{known_arch, known_os, unix_os};

/// What a build is for: Go's `build.Context`, without its file system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context {
    /// The operating system, `GOOS`.
    pub goos: Box<str>,
    /// The architecture, `GOARCH`.
    pub goarch: Box<str>,
    /// The compiler, `gc` or `gccgo`.
    pub compiler: Box<str>,
    /// Whether files that import `C` are built, and the tag `cgo` holds.
    pub cgo_enabled: bool,
    /// The minor version of the Go release: with 27, the tags `go1.1` to
    /// `go1.27` hold.
    pub release: u32,
    /// The tags of `-tags`.
    pub build_tags: Vec<Box<str>>,
    /// The tags the toolchain sets, such as `goexperiment.jsonv2` and
    /// `amd64.v1`.
    pub tool_tags: Vec<Box<str>>,
}

impl Context {
    /// Whether the tag `name` holds in this build.
    #[must_use]
    pub fn match_tag(&self, name: &str) -> bool {
        let goos = &*self.goos;
        if (self.cgo_enabled && name == "cgo")
            || name == goos
            || name == &*self.goarch
            || name == &*self.compiler
        {
            return true;
        }
        let family = match goos {
            "android" => Some("linux"),
            "illumos" => Some("solaris"),
            "ios" => Some("darwin"),
            _ => None,
        };
        if family == Some(name) || (name == "unix" && unix_os(goos)) {
            return true;
        }
        // `boringcrypto` is an old name for the experiment.
        let name = if name == "boringcrypto" {
            "goexperiment.boringcrypto"
        } else {
            name
        };
        let listed = |tags: &[Box<str>]| tags.iter().any(|tag| **tag == *name);
        listed(&self.build_tags) || listed(&self.tool_tags) || self.is_release_tag(name)
    }

    /// Whether `name` is `go1.N` for a release up to this one.
    fn is_release_tag(&self, name: &str) -> bool {
        let Some(minor) = name.strip_prefix("go1.") else {
            return false;
        };
        let plain = minor.bytes().all(|byte| byte.is_ascii_digit()) && !minor.starts_with('0');
        plain && minor.parse().is_ok_and(|minor: u32| minor <= self.release)
    }

    /// Whether the constraint `x` holds in this build.
    #[must_use]
    pub fn eval(&self, x: &Expr) -> bool {
        x.eval(|tag| self.match_tag(tag))
    }

    /// Whether the file `name` is for this build, going by its name alone:
    /// `x_GOOS.go`, `x_GOARCH.go` and `x_GOOS_GOARCH.go` are for that
    /// system only, and `_test` may follow.
    ///
    /// What is before the first `_` does not count, so `linux.go` is for
    /// every system, and neither does what is after the first `.`.
    #[must_use]
    pub fn good_os_arch_file(&self, name: &str) -> bool {
        let stem = name.split_once('.').map_or(name, |(stem, _)| stem);
        let Some((_, tail)) = stem.split_once('_') else {
            return true;
        };
        let mut words = tail.rsplit('_');
        let mut last = words.next().unwrap_or_default();
        if last == "test" {
            // With nothing before it, `test` was the only word.
            let Some(word) = words.next() else {
                return true;
            };
            last = word;
        }
        if let Some(before) = words.next()
            && known_os(before)
            && known_arch(last)
        {
            return self.match_tag(last) && self.match_tag(before);
        }
        if known_os(last) || known_arch(last) {
            return self.match_tag(last);
        }
        true
    }

    /// Whether the condition `text` of a `#cgo` line holds: Go's
    /// `matchAuto`. It is a `//go:build` expression when it has an
    /// operator or a parenthesis, and a `// +build` clause otherwise. A
    /// wrong one does not hold.
    #[must_use]
    pub fn match_auto(&self, text: &str) -> bool {
        let line = if text.contains(['&', '|', '(', ')']) {
            format!("//go:build {text}")
        } else {
            format!("// +build {text}")
        };
        buildconstraint::parse(line.as_bytes()).is_ok_and(|x| self.eval(&x))
    }

    /// Whether the file `name` is part of a package in this build: Go's
    /// `MatchFile`. `open` gives the contents of the file, owned or
    /// borrowed, and is not called when the name alone decides.
    ///
    /// A Go file counts by its name and the build constraints at its top.
    /// Other sources, such as C and assembly, count the same way.
    ///
    /// # Errors
    ///
    /// When the file cannot be opened, holds a NUL byte before the end of
    /// its imports, or has a wrong `//go:build` line. A file of another
    /// kind may also not be cut off in a comment.
    pub fn match_file<R, B>(&self, name: &str, open: R) -> Result<bool, Unmatched>
    where
        R: FnOnce() -> Result<B, Box<str>>,
        B: AsRef<[u8]>,
    {
        if name.starts_with(['_', '.']) {
            return Ok(false);
        }
        let Some(kind) = Kind::of(name) else {
            return Ok(false);
        };
        if !self.good_os_arch_file(name) {
            return Ok(false);
        }
        if kind == Kind::Syso {
            return Ok(true);
        }
        let source = open().map_err(|text| Unmatched::Unread(Unread::Open(text)))?;
        let header = head(kind, source.as_ref())
            .and_then(Header::read)
            .map_err(Unmatched::Unread)?;
        let constraint = header.constraint.map_err(Unmatched::GoBuild)?;
        Ok(constraint.is_none_or(|x| self.eval(&x)))
    }
}
