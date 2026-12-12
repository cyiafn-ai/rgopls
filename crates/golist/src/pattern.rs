//! The patterns of a command line: Go's `search.CleanPatterns` and the
//! matching of `cmd/internal/pkgpattern`.

use gopath::{clean, is_abs};

use super::paths::{has_path_prefix, is_local_import};

/// What stands for a `vendor` element while a name is matched. A
/// wildcard does not match it, so `./...` leaves vendored packages out.
const VENDOR: &str = "\0";

/// A pattern after cleaning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// The pattern.
    pub text: Box<str>,
}

impl Pattern {
    /// Go's `CleanPatterns` for one pattern.
    pub(crate) fn clean(written: &str) -> Self {
        if is_abs(written) {
            return Self {
                text: clean(written).into(),
            };
        }
        // A version after `@` is kept as it is.
        let (path, version) = match written.find('@') {
            Some(at) if !is_local_import(written) => {
                written.split_at_checked(at).unwrap_or((written, ""))
            }
            Some(_) | None => (written, ""),
        };
        let slashed = path.replace('\\', "/");
        let cleaned = match slashed.strip_prefix("./") {
            Some(_) => match clean(&slashed).as_str() {
                "." => ".".into(),
                cleaned => format!("./{cleaned}"),
            },
            None => clean(&slashed),
        };
        Self {
            text: format!("{cleaned}{version}").into(),
        }
    }

    /// Whether the pattern names directories: Go's `IsLocal`.
    pub(crate) fn is_local(&self) -> bool {
        is_local_import(&self.text) || is_abs(&self.text)
    }

    /// Whether the pattern is one of the names for a set of packages:
    /// Go's `IsMeta`.
    pub(crate) fn is_meta(&self) -> bool {
        matches!(&*self.text, "std" | "cmd" | "tool" | "work" | "all")
    }

    /// Whether the pattern has a wildcard.
    pub(crate) fn is_wild(&self) -> bool {
        self.text.contains("...")
    }

    /// Whether the pattern names one package: Go's `IsLiteral`.
    pub(crate) fn is_literal(&self) -> bool {
        !self.is_wild() && !self.is_meta()
    }
}

/// Go's `replaceVendor`: every element `vendor` but the last becomes the
/// mark that no wildcard matches.
fn mark_vendor(name: &str) -> String {
    if !name.contains("vendor") {
        return name.into();
    }
    let mut elements: Vec<&str> = name.split('/').collect();
    if let Some((_, before)) = elements.split_last_mut() {
        for element in before.iter_mut().filter(|element| **element == "vendor") {
            *element = VENDOR;
        }
    }
    elements.join("/")
}

/// Whether `name` is the pieces of `pieces` in order with a wildcard
/// between two of them. A wildcard matches any text without the vendor
/// mark.
fn matches_pieces(pieces: &[&str], name: &str) -> bool {
    let Some((first, rest)) = pieces.split_first() else {
        return false;
    };
    let Some(after) = name.strip_prefix(first) else {
        return false;
    };
    if rest.is_empty() {
        return after.is_empty();
    }
    let reach = after.find(VENDOR).unwrap_or(after.len());
    after
        .char_indices()
        .map(|(at, _)| at)
        .chain([after.len()])
        .take_while(|at| *at <= reach)
        .any(|at| {
            after
                .get(at..)
                .is_some_and(|tail| matches_pieces(rest, tail))
        })
}

/// What a name must look like to match a pattern: Go's `MatchPattern`.
#[derive(Clone, Debug)]
pub struct Matcher {
    /// The texts that match, each with `...` for a wildcard. A name
    /// matches when it matches one of them.
    forms: Vec<String>,
}

impl Matcher {
    /// The matcher of `pattern`.
    pub(crate) fn new(pattern: &str) -> Self {
        if pattern.contains(VENDOR) {
            return Self { forms: Vec::new() };
        }
        let marked = mark_vendor(pattern);
        let vendor_tail = format!("/{VENDOR}/...");
        let forms = if let Some(head) = marked.strip_suffix(&vendor_tail) {
            vec![format!("{head}/vendor"), marked.clone()]
        } else if marked == vendor_tail.get(1..).unwrap_or_default() {
            vec!["/vendor".into(), format!("/{marked}")]
        } else if let Some(head) = marked.strip_suffix("/...") {
            vec![head.into(), marked.clone()]
        } else {
            vec![marked]
        };
        Self { forms }
    }

    /// Whether `name` matches.
    pub(crate) fn matches(&self, name: &str) -> bool {
        if name.contains(VENDOR) {
            return false;
        }
        let name = mark_vendor(name);
        self.forms.iter().any(|form| {
            let pieces: Vec<&str> = form.split("...").collect();
            matches_pieces(&pieces, &name)
        })
    }
}

/// What a name must start like for it, or a name below it, to match a
/// pattern: Go's `TreeCanMatchPattern`.
#[derive(Clone, Debug)]
pub struct TreeMatcher {
    /// The pattern up to its first wildcard.
    head: Box<str>,
    /// Whether the pattern has a wildcard.
    is_wild: bool,
}

impl TreeMatcher {
    /// The matcher of `pattern`.
    pub(crate) fn new(pattern: &str) -> Self {
        let wild = pattern.find("...");
        let head = pattern.get(..wild.unwrap_or(pattern.len()));
        Self {
            head: head.unwrap_or_default().into(),
            is_wild: wild.is_some(),
        }
    }

    /// Whether `name`, or a name below it, can match.
    pub(crate) fn can_match(&self, name: &str) -> bool {
        let leads_there = name.len() <= self.head.len() && has_path_prefix(&self.head, name);
        leads_there || (self.is_wild && name.starts_with(&*self.head))
    }
}

#[cfg(test)]
mod tests {
    use super::{Matcher, Pattern, TreeMatcher};

    #[test]
    fn a_tree_can_match_as_go_says_it_can() {
        // The table of Go's own test of `TreeCanMatchPattern`.
        for (pattern, matching, others) in [
            ("...", "foo", ""),
            ("net", "net", "net/http"),
            ("net/http", "net net/http", ""),
            ("net...", "net netchan net/http", "not/http not/net/http"),
            ("net/...", "net net/http", "not/http netchan"),
            ("abc.../def", "abcxyz", "xyzabc"),
            ("x/y/z/...", "x x/y x/y/z x/y/z/w", ""),
            ("x/y/z", "x x/y x/y/z", "x/y/z/w"),
            ("x/.../y/z", "x/a/b/c", "y/x/a/b/c"),
        ] {
            let matcher = TreeMatcher::new(pattern);
            for name in matching.split_whitespace() {
                assert!(matcher.can_match(name), "{pattern} can match {name}");
            }
            for name in others.split_whitespace() {
                assert!(!matcher.can_match(name), "{pattern} cannot match {name}");
            }
        }
    }

    #[test]
    fn patterns_are_cleaned_as_go_cleans_them() {
        // Answers of Go's `search.CleanPatterns`.
        for (written, wanted) in [
            (".", "."),
            ("./", "."),
            ("./.", "."),
            ("./a/../b", "./b"),
            ("./...", "./..."),
            ("a//b/", "a/b"),
            ("a\\b", "a/b"),
            ("../x/", "../x"),
            ("/a/b/../c/", "/a/c"),
            ("./../a", "./../a"),
            ("a//b@v1.2.3", "a/b@v1.2.3"),
            ("./a@b/", "./a@b"),
        ] {
            assert_eq!(&*Pattern::clean(written).text, wanted, "{written}");
        }
    }

    #[test]
    fn a_wildcard_matches_as_go_matches_it() {
        // The table of Go's own test of `MatchPattern`, and some more
        // answers of it.
        for (pattern, matching, others) in [
            ("...", "foo x.../vendor", "foo/vendor/bar"),
            ("net", "net", "net/http netchan"),
            ("net/http", "net/http", "net net/http/httputil"),
            ("net...", "net net/http netchan", "not/http not/net/http"),
            ("net/...", "net net/http", "not/http not/net/http netchan"),
            ("./...", "./vendor", "./vendor/foo ./vendor/foo/vendor"),
            (
                "./vendor/...",
                "./vendor/foo ./vendor/foo/vendor",
                "./vendor/foo/vendor/bar",
            ),
            (
                "mycmd/vendor/...",
                "mycmd/vendor mycmd/vendor/foo mycmd/vendor/foo/vendor",
                "mycmd/vendor/foo/vendor/bar",
            ),
            ("x/vendor/y", "x/vendor/y", "x/vendor"),
            (
                "x/vendor/y/...",
                "x/vendor/y x/vendor/y/z x/vendor/y/vendor x/vendor/y/z/vendor",
                "x/vendor/y/vendor/z",
            ),
            (
                ".../vendor/...",
                "x/vendor/y x/vendor/y/z x/vendor/y/vendor x/vendor/y/z/vendor",
                "x/vendor/y/vendor/z",
            ),
            ("./.../vendor/...", "./a/vendor/b", "./a/vendor/b/vendor/c"),
            ("./...", "./. ./a ./a/b", "a .a"),
            ("./a...", "./a ./ab ./a/b", "./b"),
            ("a...b...c", "abc axbyc a/b/c", "ab acb"),
            ("vendor/...", "/vendor /vendor/foo", "vendor vendor/foo"),
            (
                "./a/...",
                "./a ./a/vendor",
                "./a/vendor/b ./a/vendor/b/vendor",
            ),
            // The mark that stands for a vendor element matches nothing.
            ("./...", "", "./a\0b"),
        ] {
            let matcher = Matcher::new(pattern);
            for name in matching.split_whitespace() {
                assert!(matcher.matches(name), "{pattern} matches {name}");
            }
            for name in others.split_whitespace() {
                assert!(!matcher.matches(name), "{pattern} does not match {name}");
            }
        }
    }
}
