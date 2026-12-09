//! What the head of a Go file says of the package it is in: the
//! package clause, the imports and the comments the `go` command
//! reads. gopls compares these before and after a change to a file,
//! and asks the command about the file again when they differ: its
//! `metadataChanges`.

use std::collections::BTreeSet;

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

/// A file as a view saw it last or sees it now: its head and the
/// comments the `go` command reads. A file that is not there has
/// neither.
pub type Seen<'a> = Option<(&'a Head, &'a [Box<[u8]>])>;

/// What a change to a file does to what the `go` command said of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Regroup {
    /// Nothing: the command would say the same.
    #[default]
    Stays,
    /// The file may have other imports or other build constraints
    /// now, so the command is asked about it again.
    Asks,
    /// The file may be of another package now, or it came or went:
    /// the command is asked again, also about the packages of the
    /// files beside it.
    Moves,
}

/// What the change of a file means for the packages of a view: the
/// three answers of gopls's `metadataChanges`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Regrouped {
    /// What it does to the answer of the `go` command.
    pub how: Regroup,
    /// Whether an import may have gone with it, which can mend a
    /// package that had an error.
    pub unimports: bool,
}

/// What the change of a file from `old` to `new` means for the
/// packages: whether the file may have another package or other
/// imports now, so that what the `go` command said of it no longer
/// holds. gopls's `metadataChanges`.
pub fn regrouped(old: Seen<'_>, new: Seen<'_>) -> Regrouped {
    let (Some((old, old_marks)), Some((new, new_marks))) = (old, new) else {
        // A file that came or went. gopls takes a file that is not
        // there for one that may have lost an import.
        let how = if old.is_some() == new.is_some() {
            Regroup::Stays
        } else {
            Regroup::Moves
        };
        return Regrouped {
            how,
            unimports: new.is_none(),
        };
    };
    // The command fails for a head it cannot parse, so one that
    // parses now is asked about again.
    if (old.broken && !new.broken) || old.name != new.name {
        return Regrouped {
            how: Regroup::Moves,
            unimports: true,
        };
    }
    let unimports = !old.imports.is_subset(&new.imports);
    let asks = old.imports != new.imports || old_marks != new_marks;
    Regrouped {
        how: if asks { Regroup::Asks } else { Regroup::Stays },
        unimports,
    }
}

#[cfg(test)]
mod tests {
    use super::{Head, Marks, Regroup, Regrouped, Seen, edit_may_mark, marks, regrouped};

    /// Whether gopls asks the `go` command again when a file whose
    /// text was `old` gets the text `new`.
    fn asks(old: &str, new: &str) -> bool {
        let heads = [old, new].map(|text| (Head::of(text.as_bytes()), marks(text.as_bytes())));
        let [old, new]: [Seen<'_>; 2] =
            heads.each_ref().map(|(head, marks)| Some((head, &**marks)));
        regrouped(old, new).how != Regroup::Stays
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
        // gopls takes a file that is not there for one that may
        // have lost an import.
        let table = [
            (None, None, Regroup::Stays, true),
            (None, there, Regroup::Moves, false),
            (there, None, Regroup::Moves, true),
            (there, there, Regroup::Stays, false),
        ];
        for (old, new, how, unimports) in table {
            assert_eq!(regrouped(old, new), Regrouped { how, unimports });
        }
    }

    #[test]
    fn a_change_says_whether_the_file_moved_and_whether_an_import_went() {
        let moves = Regroup::Moves;
        let table = [
            (
                "package a\n",
                "package a\n\nvar X int\n",
                Regroup::Stays,
                false,
            ),
            // Another package, or a head that parses now.
            ("package a\n", "package b\n", moves, true),
            ("package\n", "package a\n", moves, true),
            // An import that came is none that went.
            (
                "package a\n",
                "package a\nimport \"fmt\"\n",
                Regroup::Asks,
                false,
            ),
            (
                "package a\nimport \"fmt\"\n",
                "package a\n",
                Regroup::Asks,
                true,
            ),
            (
                "package a\nimport \"fmt\"\n",
                "package a\nimport \"os\"\n",
                Regroup::Asks,
                true,
            ),
            (
                "package a\n",
                "//go:build linux\n\npackage a\n",
                Regroup::Asks,
                false,
            ),
        ];
        for (old, new, how, unimports) in table {
            let heads = [old, new].map(|text| (Head::of(text.as_bytes()), marks(text.as_bytes())));
            let [was, is]: [Seen<'_>; 2] =
                heads.each_ref().map(|(head, marks)| Some((head, &**marks)));
            assert_eq!(
                regrouped(was, is),
                Regrouped { how, unimports },
                "{old:?} {new:?}"
            );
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
}
