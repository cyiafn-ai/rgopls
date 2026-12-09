//! The build constraint a Go file has before its package clause, as
//! gopls reads it: whether there is one, and whether it makes the
//! file a program of its own.

use std::borrow::Cow;

use buildconstraint::{Expr, Truth};
use gosyntax::ast::CommentGroup;
use gosyntax::parser::{self, Mode};

/// What a build constraint comes to while only some tags are known:
/// the three values of gopls's `isStandaloneFile`, in their order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Holds {
    No,
    #[default]
    Unknown,
    Yes,
}

impl Truth for Holds {
    fn not(self) -> Self {
        match self {
            Self::No => Self::Yes,
            Self::Unknown => Self::Unknown,
            Self::Yes => Self::No,
        }
    }

    fn and(self, other: Self) -> Self {
        self.min(other)
    }

    fn or(self, other: Self) -> Self {
        self.max(other)
    }
}

/// The build constraint of the comments `lines`, those before the
/// package clause of a file: the last `//go:build` line, or else all
/// `// +build` lines together. gopls's `buildConstraints`.
fn constraint<'a, I>(lines: I) -> Option<Expr>
where
    I: Iterator<Item = Cow<'a, [u8]>>,
{
    let (mut go_build, mut plus_build) = (None, None::<Expr>);
    for line in lines {
        let Ok(parsed) = buildconstraint::parse(&line) else {
            continue;
        };
        if buildconstraint::is_plus_build(&line) {
            plus_build = Some(match plus_build {
                Some(all) => all.and(&parsed),
                None => parsed,
            });
        } else {
            go_build = Some(parsed);
        }
    }
    go_build.or(plus_build)
}

/// What the package clause of a Go file says to gopls.
struct Clause {
    /// Whether it names the package `main`.
    main: bool,
    /// The build constraint of the comments before the name.
    constraint: Option<Expr>,
}

/// The package clause of the Go source `text`. Nothing for a clause
/// that does not parse.
fn clause(text: &[u8]) -> Option<Clause> {
    let parsed = parser::parse_file(text, Mode::PACKAGE_CLAUSE_ONLY | Mode::PARSE_COMMENTS);
    let tree = &parsed.tree;
    // A clause that does not parse has no name.
    let name = tree.get(tree.file().name?);
    // The parser reads on to the end of the line of the clause, so a
    // comment may come after the name.
    let before = |group: &&CommentGroup| {
        let first = tree.list(group.list).first();
        first.is_some_and(|first| first.slash <= name.pos)
    };
    let groups = tree.all::<CommentGroup>().iter().filter(before);
    let comments = groups.flat_map(|group| tree.list(group.list));
    let constraint = constraint(comments.map(|comment| comment.text(text)));
    Some(Clause {
        main: *name.name(text) == *b"main",
        constraint,
    })
}

/// Whether the Go source `text` has a build constraint before the
/// name of its package.
pub fn is_constrained(text: &[u8]) -> bool {
    clause(text).is_some_and(|clause| clause.constraint.is_some())
}

/// Whether the Go source `text` is a program of one file, which the
/// `go` command is asked about by its path: the file is in the
/// package `main`, and its build constraint fails while the `tags`
/// are not set and may hold when they are, whatever the other tags.
/// gopls's `isStandaloneFile`.
pub fn is_standalone(text: &[u8], tags: &[String]) -> bool {
    let Some(Clause {
        main: true,
        constraint: Some(constraint),
    }) = clause(text)
    else {
        return false;
    };
    let with = |set: Holds| {
        let of = |tag: &str| {
            if tags.iter().any(|known| known == tag) {
                set
            } else {
                Holds::Unknown
            }
        };
        constraint.eval_as(of)
    };
    with(Holds::No) == Holds::No && with(Holds::Yes) != Holds::No
}

#[cfg(test)]
mod tests {
    use super::{is_constrained, is_standalone};

    #[test]
    fn a_constraint_counts_before_the_name_of_the_package_alone() {
        let table = [
            ("//go:build x\n\npackage a\n", true),
            ("// +build x\n\npackage a\n", true),
            ("// Package a.\npackage a\n", false),
            ("package a\n\n//go:build x\n", false),
            ("package a //go:build x\n", false),
            ("//go:build x\n\npackage\n", false),
            ("/* //go:build x */\npackage a\n", false),
        ];
        for (text, constrained) in table {
            assert_eq!(is_constrained(text.as_bytes()), constrained, "{text:?}");
        }
    }

    /// A text, the tags of programs of one file, and whether the
    /// text is such a program.
    type Program<'a> = (&'static str, &'a [String], bool);

    #[test]
    fn a_program_of_one_file_fails_without_its_tags_and_may_hold_with_them() {
        let ignore = ["ignore".to_owned()];
        let both = ["ignore".to_owned(), "script".to_owned()];
        let table: [Program<'_>; 8] = [
            ("//go:build ignore\n\npackage main\n", &ignore, true),
            ("//go:build ignore\n\npackage a\n", &ignore, false),
            ("package main\n", &ignore, false),
            // Every line in the old form counts.
            (
                "// +build linux\n// +build ignore\n\npackage main\n",
                &ignore,
                true,
            ),
            // A constraint that fails with the tags too is none of a
            // program.
            (
                "//go:build ignore && !script\n\npackage main\n",
                &ignore,
                true,
            ),
            (
                "//go:build ignore && !script\n\npackage main\n",
                &both,
                false,
            ),
            // Neither is a clause that does not parse.
            ("//go:build ignore\n\npackage main x\n", &ignore, false),
            ("//go:build ignore\n\npackage main // x\n", &ignore, true),
        ];
        for (text, tags, standalone) in table {
            assert_eq!(is_standalone(text.as_bytes(), tags), standalone, "{text}");
        }
    }
}
