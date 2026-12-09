//! What the head of a Go file says of the package it is in: the
//! package clause, the imports and the comments the `go` command
//! reads. gopls compares these before and after a change to a file,
//! and asks the command about the file again when they differ: its
//! `metadataChanges`.

use std::borrow::Cow;
use std::collections::BTreeSet;

use buildconstraint::{Expr, Truth};
use gosyntax::ast::{Comment, CommentGroup, ImportSpec, Tree};
use gosyntax::literal::unquote_bytes;
use gosyntax::parser::{self, Mode};
use protocol::{Mapper, Range};

/// What the comments that say a file is generated start with, and
/// what they end with: Go's `ast.IsGenerated`.
const GENERATED: (&[u8], &[u8]) = (b"// Code generated ", b" DO NOT EDIT.");

/// What a comment the `go` command reads has in it, whichever it is:
/// one of these, or the comment is none of them.
const MARKS: [&[u8]; 3] = [b"//go:embed", b"//go:build", b"+build"];

/// The longest of [`MARKS`], less one: how far before and after a
/// change a mark can reach that the change makes.
const REACH: usize = 9;

/// The head of a Go file, read as gopls's `parsego.Header` reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Head {
    /// Where the package clause names the package, if the parser
    /// found a name: gopls's `orphanedFileDiagnosticRange`.
    name_at: Option<Range>,
    /// Whether a comment before the package clause says the file is
    /// generated.
    generated: bool,
    /// The name of the package, which is empty for a file the parser
    /// gave up on.
    name: Box<[u8]>,
    /// Whether the parser found anything wrong up to the last import.
    broken: bool,
    /// The import paths that may name a package, each as it is
    /// written.
    imports: BTreeSet<Box<[u8]>>,
}

/// Whether `path`, an import path as it is written, may name a
/// package: gopls's `validImportPath`.
fn may_import(path: &[u8]) -> bool {
    unquote_bytes(path).is_ok_and(|path| path.last().is_some_and(|&last| last != b'/'))
}

/// Whether the comments of `tree`, the head of the file `text`, say
/// before the package clause that the file is generated.
fn says_generated(tree: &Tree, text: &[u8]) -> bool {
    let package = tree.file().package_pos;
    let before = |comment: &&Comment| comment.slash <= package;
    let says = |comment: &Comment| {
        let whole = comment.text(text);
        whole.split(|&byte| byte == b'\n').any(|line| {
            line.strip_prefix(GENERATED.0)
                .is_some_and(|rest| rest.ends_with(GENERATED.1))
        })
    };
    let mut groups = tree.all::<CommentGroup>().iter();
    // Go looks at each group up to its first comment after the clause.
    groups.any(|group| tree.list(group.list).iter().take_while(before).any(says))
}

impl Head {
    /// Where the package clause names the package.
    pub const fn name_at(&self) -> Option<Range> {
        self.name_at
    }

    /// Whether the file says it is generated.
    pub const fn is_generated(&self) -> bool {
        self.generated
    }

    /// The head of the Go source `text`.
    pub fn of(text: &[u8]) -> Self {
        let mode = Mode::ALL_ERRORS | Mode::PARSE_COMMENTS | Mode::IMPORTS_ONLY;
        let parsed = parser::parse_file(text, mode);
        let tree = &parsed.tree;
        // Only a file the parser gave up on has no name, and Go keeps
        // nothing else of such a file either.
        let Some(name) = tree.file().name else {
            return Self {
                broken: true,
                ..Self::default()
            };
        };
        let name = tree.get(name);
        let (start, end) = (name.pos.offset(), name.end().offset());
        // A position counts from the start of its line, and no name
        // ends a line: the text up to the name places it as the whole
        // text does, without a look at the lines that follow.
        let upto = text.get(..end).unwrap_or(text);
        let written = |spec: &ImportSpec| tree.get(spec.path).value(text).into_owned();
        let imports = tree.all::<ImportSpec>().iter().map(written);
        Self {
            name_at: Mapper::new(upto).offset_range(start, end).ok(),
            generated: says_generated(tree, text),
            name: name.name(text).into(),
            broken: !parsed.errors.is_empty(),
            imports: imports
                .filter(|path| may_import(path))
                .map(Vec::into_boxed_slice)
                .collect(),
        }
    }
}

/// The comments of a file that the `go` command reads: build
/// constraints and what to embed, in the order of the file.
pub type Marks = Vec<Box<[u8]>>;

/// Whether `comment`, the text of a comment, is one the `go` command
/// reads: gopls's `buildConstraintOrEmbedRe`.
fn is_mark(comment: &[u8]) -> bool {
    let Some(rest) = comment.strip_prefix(b"//") else {
        return false;
    };
    if rest.starts_with(b"go:embed") || rest.starts_with(b"go:build") {
        return true;
    }
    let space = |byte: &u8| matches!(byte, b'\t' | b'\n' | b'\x0c' | b'\r' | b' ');
    let blank = rest.iter().take_while(|byte| space(byte)).count();
    rest.get(blank..)
        .is_some_and(|rest| rest.starts_with(b"+build"))
}

/// Whether `text` has what every comment the `go` command reads has.
fn may_mark(text: &[u8]) -> bool {
    MARKS.iter().any(|mark| {
        text.windows(mark.len())
            .any(|window| window.first() == mark.first() && window == *mark)
    })
}

/// Whether the text that came in place of the bytes from `start` in
/// `text`, `len` bytes long, may have made a comment the `go` command
/// reads, with the bytes around it.
pub fn edit_may_mark(text: &[u8], start: usize, len: usize) -> bool {
    let from = start.saturating_sub(REACH);
    let to = text.len().min(start + len + REACH);
    text.get(from..to).is_none_or(may_mark)
}

/// The comments of the Go source `text` that the `go` command reads:
/// gopls's `extractMagicComments`, of the file parsed in full.
pub fn marks(text: &[u8]) -> Marks {
    // Most files have none, which shows without a parse.
    if !may_mark(text) {
        return Marks::new();
    }
    let parsed = parser::parse_file(text, Mode::ALL_ERRORS | Mode::PARSE_COMMENTS);
    // A file whose package clause does not parse has no comments.
    let tree = &parsed.tree;
    let groups = tree.all::<CommentGroup>().iter();
    let comments = groups.flat_map(|group| tree.list(group.list));
    let texts = comments.map(|comment| comment.text(text));
    texts
        .filter(|comment| is_mark(comment))
        .map(|comment| comment.into_owned().into_boxed_slice())
        .collect()
}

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

/// Whether the Go source `text` is a program of one file, which the
/// `go` command is asked about by its path: the file is in the
/// package `main`, and its build constraint fails while the `tags`
/// are not set and may hold when they are, whatever the other tags.
/// gopls's `isStandaloneFile`.
pub fn is_standalone(text: &[u8], tags: &[String]) -> bool {
    let parsed = parser::parse_file(text, Mode::PACKAGE_CLAUSE_ONLY | Mode::PARSE_COMMENTS);
    let tree = &parsed.tree;
    // A clause that does not parse has no name.
    let Some(name) = tree.file().name else {
        return false;
    };
    let name = tree.get(name);
    if *name.name(text) != *b"main" {
        return false;
    }
    // The parser reads on to the end of the line of the clause, so a
    // comment may come after the name.
    let before = |group: &&CommentGroup| {
        let first = tree.list(group.list).first();
        first.is_some_and(|first| first.slash <= name.pos)
    };
    let groups = tree.all::<CommentGroup>().iter().filter(before);
    let comments = groups.flat_map(|group| tree.list(group.list));
    let Some(constraint) = constraint(comments.map(|comment| comment.text(text))) else {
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

/// A file as a view saw it last or sees it now: its head and the
/// comments the `go` command reads. A file that is not there has
/// neither.
pub type Seen<'a> = Option<(&'a Head, &'a [Box<[u8]>])>;

/// Whether the change of a file from `old` to `new` may give the file
/// another package or other imports, so that what the `go` command
/// said of it no longer holds: gopls's `metadataChanges`.
pub fn regroups(old: Seen<'_>, new: Seen<'_>) -> bool {
    let (Some((old, old_marks)), Some((new, new_marks))) = (old, new) else {
        // A file that came or went.
        return old.is_some() != new.is_some();
    };
    // The command fails for a head it cannot parse, so one that
    // parses now is asked about again.
    (old.broken && !new.broken)
        || old.name != new.name
        || old.imports != new.imports
        || old_marks != new_marks
}

#[cfg(test)]
mod tests {
    use super::{Head, Marks, Seen, edit_may_mark, is_standalone, marks, regroups};

    /// Whether gopls asks the `go` command again when a file whose
    /// text was `old` gets the text `new`.
    fn asks(old: &str, new: &str) -> bool {
        let heads = [old, new].map(|text| (Head::of(text.as_bytes()), marks(text.as_bytes())));
        let [old, new]: [Seen<'_>; 2] =
            heads.each_ref().map(|(head, marks)| Some((head, &**marks)));
        regroups(old, new)
    }

    #[test]
    fn a_change_to_the_head_asks_the_go_command_again() {
        let cases = [
            ("package a\n", "package a\n\nvar X int\n", false),
            ("package a\n", "package b\n", true),
            ("package a\n", "package a\nimport \"fmt\"\n", true),
            ("package a\nimport \"fmt\"\n", "package a\n", true),
            (
                "package a\nimport \"fmt\"\n",
                "package a\nimport `fmt`\n",
                true,
            ),
            // A path that cannot name a package is none.
            ("package a\n", "package a\nimport \"\"\n", false),
            ("package a\n", "package a\nimport \"a/\"\n", false),
            ("package a\n", "package a\nimport fmt\n", false),
            // A head that parses now is another, one that broke is not.
            ("package\n", "package a\n", true),
            ("", "package\n", false),
            ("package a\n", "package a\nimport (\n", false),
            ("package a\nimport (\n", "package a\n", true),
            // The comments the go command reads, wherever they are.
            ("package a\n", "//go:build linux\n\npackage a\n", true),
            (
                "package a\n",
                "package a\n\n//go:embed x\nvar X string\n",
                true,
            ),
            ("package a\n", "// +build linux\n\npackage a\n", true),
            ("package a\n", "//\t +build linux\n\npackage a\n", true),
            ("package a\n", "package a\n\n// go:build linux\n", false),
            (
                "package a\n",
                "package a\n\n/* //go:build linux */\n",
                false,
            ),
            (
                "package a\n",
                "package a\n\nvar X = \"//go:build x\"\n",
                false,
            ),
            (
                "//go:build a\n\npackage a\n",
                "//go:build b\n\npackage a\n",
                true,
            ),
            (
                "//go:build a\n\npackage a\n",
                "//go:build a\n\npackage a\n\nvar X int\n",
                false,
            ),
        ];
        let wrong: Vec<_> = cases
            .iter()
            .filter(|(old, new, asked)| asks(old, new) != *asked)
            .collect();
        assert_eq!(wrong, Vec::<&(&str, &str, bool)>::new());
    }

    #[test]
    fn a_file_that_comes_or_goes_asks_the_go_command_again() {
        let head = Head::of(b"package a\n");
        let there: Seen<'_> = Some((&head, &[]));
        let table = [
            (None, None, false),
            (None, there, true),
            (there, None, true),
            (there, there, false),
        ];
        for (old, new, asked) in table {
            assert_eq!(regroups(old, new), asked);
        }
    }

    #[test]
    fn the_head_says_where_the_name_is_and_whether_the_file_is_generated() {
        let head = Head::of(b"// Code generated by x. DO NOT EDIT.\n\npackage mod\n");
        let at = head.name_at.unwrap();
        assert_eq!(
            (at.start.line, at.start.character, at.end.character),
            (2, 8, 11)
        );
        let table = [
            ("// Code generated by x. DO NOT EDIT.\n\npackage a\n", true),
            (
                "/*\n// Code generated by x. DO NOT EDIT.\n*/\npackage a\n",
                true,
            ),
            ("package a\n\n// Code generated by x. DO NOT EDIT.\n", false),
            ("// Code generated by x. DO NOT EDIT\n\npackage a\n", false),
            ("//Code generated by x. DO NOT EDIT.\n\npackage a\n", false),
            ("// Code generated by x. DO NOT EDIT.\n\npackage\n", false),
        ];
        for (text, generated) in table {
            assert_eq!(Head::of(text.as_bytes()).generated, generated, "{text}");
        }
        assert_eq!(Head::of(b"package\n").name_at, None);
    }

    #[test]
    fn an_edit_far_from_a_mark_makes_none() {
        let text = b"package a\n\nvar X = 1 +build\n";
        // The edit that wrote `1` is next to what could be a mark.
        assert!(edit_may_mark(text, 19, 1));
        // The one that wrote the name of the package is not.
        assert!(!edit_may_mark(text, 8, 1));
        // An edit that reaches past the end is looked at in full.
        assert!(edit_may_mark(text, 40, 1));
        // One inside a mark changes the mark.
        assert!(edit_may_mark(b"//go:build x\n\npackage a\n", 6, 1));
    }

    #[test]
    fn a_file_without_a_package_clause_has_no_marks() {
        assert_eq!(marks(b"//go:build x\n\npackage a\n").len(), 1);
        assert_eq!(marks(b"//go:build x\n\nfunc f() {}\n"), Marks::new());
        assert_eq!(marks(b"//go:build x\n\npackage\n"), Marks::new());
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
