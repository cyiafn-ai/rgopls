//! The edits: Go's `TestSetRequire` and `TestSortBlocks`, and the
//! comparison with Go's `DropRequire`, `AddReplace`, `SetRequire` and
//! `Cleanup` on recorded answers.

use std::borrow::Cow;
use std::fmt::Write as _;

use gosyntax::literal::{quote_bytes, unquote_bytes};
use gounicode::lossy;

use super::super::amend::sort_blocks;
use super::super::{Conflict, File, FileSyntax, LineId, ModuleAt, Requirement, Text, format};
use super::{compare_recorded, compare_seeds, tokens, tree};

/// A requirement of a table: the path, the version, and whether it is
/// indirect.
struct Wanted(&'static str, &'static str, bool);

/// A case of Go's `setRequireTests`.
struct SetCase {
    name: &'static str,
    before: &'static str,
    wanted: &'static [Wanted],
    after: &'static str,
}

/// Go's `setRequireTests`.
const SET_REQUIRE: [SetCase; 6] = [
    SetCase {
        name: "https://golang.org/issue/45932",
        before: "module m\nrequire (\n\tx.y/a v1.2.3 //indirect\n\tx.y/b v1.2.3\n\tx.y/c v1.2.3\n)\n",
        wanted: &[
            Wanted("x.y/a", "v1.2.3", false),
            Wanted("x.y/b", "v1.2.3", false),
            Wanted("x.y/c", "v1.2.3", false),
        ],
        after: "module m\nrequire (\n\tx.y/a v1.2.3\n\tx.y/b v1.2.3\n\tx.y/c v1.2.3\n)\n",
    },
    SetCase {
        name: "existing",
        before: "module m\nrequire (\n\tx.y/b v1.2.3\n\n\tx.y/a v1.2.3\n\tx.y/d v1.2.3\n)\n",
        wanted: &[
            Wanted("x.y/a", "v1.2.3", false),
            Wanted("x.y/b", "v1.2.3", false),
            Wanted("x.y/c", "v1.2.3", false),
        ],
        after: "module m\nrequire (\n\tx.y/a v1.2.3\n\tx.y/b v1.2.3\n\tx.y/c v1.2.3\n)\n",
    },
    SetCase {
        name: "existing_indirect",
        before: "module m\nrequire (\n\tx.y/a v1.2.3\n\tx.y/b v1.2.3 //\n\tx.y/c v1.2.3 //c\n\tx.y/d v1.2.3 //   c\n\tx.y/e v1.2.3 // indirect\n\tx.y/f v1.2.3 //indirect\n\tx.y/g v1.2.3 //\tindirect\n)\n",
        wanted: &[
            Wanted("x.y/a", "v1.2.3", true),
            Wanted("x.y/b", "v1.2.3", true),
            Wanted("x.y/c", "v1.2.3", true),
            Wanted("x.y/d", "v1.2.3", true),
            Wanted("x.y/e", "v1.2.3", true),
            Wanted("x.y/f", "v1.2.3", true),
            Wanted("x.y/g", "v1.2.3", true),
        ],
        after: "module m\nrequire (\n\tx.y/a v1.2.3 // indirect\n\tx.y/b v1.2.3 // indirect\n\tx.y/c v1.2.3 // indirect; c\n\tx.y/d v1.2.3 // indirect; c\n\tx.y/e v1.2.3 // indirect\n\tx.y/f v1.2.3 //indirect\n\tx.y/g v1.2.3 //\tindirect\n)\n",
    },
    SetCase {
        name: "existing_multi",
        before: "module m\nrequire x.y/a v1.2.3\nrequire x.y/b v1.2.3\nrequire x.y/c v1.0.0 // not v1.2.3!\nrequire x.y/d v1.2.3 // comment kept\nrequire x.y/e v1.2.3 // comment kept\nrequire x.y/f v1.2.3 // indirect\nrequire x.y/g v1.2.3 // indirect\n",
        wanted: &[
            Wanted("x.y/h", "v1.2.3", false),
            Wanted("x.y/a", "v1.2.3", false),
            Wanted("x.y/b", "v1.2.3", false),
            Wanted("x.y/c", "v1.2.3", false),
            Wanted("x.y/d", "v1.2.3", false),
            Wanted("x.y/e", "v1.2.3", true),
            Wanted("x.y/f", "v1.2.3", false),
            Wanted("x.y/g", "v1.2.3", false),
        ],
        after: "module m\nrequire x.y/a v1.2.3\n\nrequire x.y/b v1.2.3\n\nrequire x.y/c v1.2.3 // not v1.2.3!\n\nrequire x.y/d v1.2.3 // comment kept\n\nrequire x.y/e v1.2.3 // indirect; comment kept\n\nrequire x.y/f v1.2.3\n\nrequire (\n\tx.y/g v1.2.3\n\tx.y/h v1.2.3\n)\n",
    },
    SetCase {
        name: "existing_duplicate",
        before: "module m\nrequire (\n\tx.y/a v1.0.0 // zero\n\tx.y/a v1.1.0 // one\n\tx.y/a v1.2.3 // two\n)\n",
        wanted: &[Wanted("x.y/a", "v1.2.3", true)],
        after: "module m\nrequire x.y/a v1.2.3 // indirect; zero\n",
    },
    SetCase {
        name: "existing_duplicate_multi",
        before: "module m\nrequire x.y/a v1.0.0 // zero\nrequire x.y/a v1.1.0 // one\nrequire x.y/a v1.2.3 // two\n",
        wanted: &[Wanted("x.y/a", "v1.2.3", true)],
        after: "module m\nrequire x.y/a v1.2.3 // indirect; zero\n",
    },
];

/// The cases of Go's `sortBlocksTests` that are sound files: a name, the
/// file, and the file with its blocks sorted. The two cases left out
/// have a block of no directive, which only Go's lax mode reads.
const SORT_BLOCKS: [[&str; 3]; 6] = [
    [
        "exclude_duplicates_removed",
        "module m\nexclude x.y/z v1.0.0 // a\nexclude x.y/z v1.0.0 // b\nexclude (\n\tx.y/w v1.1.0\n\tx.y/z v1.0.0 // c\n)\n",
        "module m\nexclude x.y/z v1.0.0 // a\nexclude (\n\tx.y/w v1.1.0\n)",
    ],
    [
        "replace_duplicates_removed",
        "module m\nreplace x.y/z v1.0.0 => ./a\nreplace x.y/z v1.1.0 => ./b\nreplace (\n\tx.y/z v1.0.0 => ./c\n)\n",
        "module m\nreplace x.y/z v1.1.0 => ./b\nreplace (\n\tx.y/z v1.0.0 => ./c\n)\n",
    ],
    [
        "retract_duplicates_not_removed",
        "module m\n// block\nretract (\n\tv1.0.0 // one\n\tv1.0.0 // two\n)",
        "module m\n// block\nretract (\n\tv1.0.0 // one\n\tv1.0.0 // two\n)",
    ],
    [
        "sort_retract",
        "module m\nretract (\n\t[v1.2.0, v1.3.0]\n\t[v1.1.0, v1.3.0]\n\t[v1.1.0, v1.2.0]\n\tv1.0.0\n\tv1.1.0\n\tv1.2.0\n\tv1.3.0\n\tv1.4.0\n)\n",
        "module m\nretract (\n\tv1.4.0\n\tv1.3.0\n\t[v1.2.0, v1.3.0]\n\tv1.2.0\n\t[v1.1.0, v1.3.0]\n\t[v1.1.0, v1.2.0]\n\tv1.1.0\n\tv1.0.0\n)\n",
    ],
    [
        "sort_exclude_go121_semver",
        "module m\ngo 1.21\nexclude (\n\tb.example/m v0.9.0\n\ta.example/m v1.0.0\n\tb.example/m v0.10.0\n\tc.example/m v1.1.0\n\tb.example/m v0.11.0\n)",
        "module m\ngo 1.21\nexclude (\n\ta.example/m v1.0.0\n\tb.example/m v0.9.0\n\tb.example/m v0.10.0\n\tb.example/m v0.11.0\n\tc.example/m v1.1.0\n)\n",
    ],
    [
        "sort_exclude_!go121_lexicographically",
        "module m\nexclude (\n\tb.example/m v0.9.0\n\ta.example/m v1.0.0\n\tb.example/m v0.10.0\n\tc.example/m v1.1.0\n\tb.example/m v0.11.0\n)",
        "module m\nexclude (\n\ta.example/m v1.0.0\n\tb.example/m v0.10.0\n\tb.example/m v0.11.0\n\tb.example/m v0.9.0\n\tc.example/m v1.1.0\n)\n",
    ],
];

/// A file read and printed, which is how Go's `testEdit` brings the file
/// it expects into standard style.
fn printed(text: &str) -> String {
    let file = File::parse("out", text.as_bytes()).unwrap();
    lossy(&format(&file.syntax)).into_owned()
}

/// Go's `TestSetRequire`: after `SetRequire` and `Cleanup` the file
/// prints as expected, and has the requirements that were asked for.
#[test]
fn set_require_matches_go_tests() {
    for case in &SET_REQUIRE {
        let mut file = File::parse("in", case.before.as_bytes()).unwrap();
        let wanted: Vec<Requirement<'_>> = case.wanted.iter().map(requirement).collect();
        file.set_require(&wanted).unwrap();
        file.cleanup();
        let name = case.name;
        assert_eq!(lossy(&format(&file.syntax)), printed(case.after), "{name}");
        assert_eq!(file.requires.len(), wanted.len(), "{name}");
    }
}

/// A requirement of a table as [`File::set_require`] takes it.
fn requirement(wanted: &Wanted) -> Requirement<'_> {
    let module = ModuleAt {
        path: wanted.0.as_bytes(),
        version: wanted.1.as_bytes(),
    };
    Requirement {
        module,
        indirect: wanted.2,
    }
}

/// Go's `TestSortBlocks`, which does not call `Cleanup`.
#[test]
fn sort_blocks_matches_go_tests() {
    for [name, before, after] in SORT_BLOCKS {
        let mut file = File::parse("in", before.as_bytes()).unwrap();
        sort_blocks(&mut file);
        assert_eq!(lossy(&format(&file.syntax)), printed(after), "{name}");
    }
}

/// Two versions of one path are refused, where Go panics, and the file
/// is as it was.
#[test]
fn set_require_refuses_two_versions() {
    let text = b"require x.y/a v1.0.0\n";
    let mut file = File::parse("go.mod", text).unwrap();
    let ask = |version: &'static str| Requirement {
        module: ModuleAt {
            path: b"x.y/b",
            version: version.as_bytes(),
        },
        indirect: false,
    };
    let conflict = file
        .set_require(&[ask("v1.0.0"), ask("v1.1.0")])
        .unwrap_err();
    let want = Conflict {
        path: (*b"x.y/b").into(),
        versions: [(*b"v1.0.0").into(), (*b"v1.1.0").into()],
    };
    assert_eq!(conflict, want);
    assert_eq!(
        conflict.to_string(),
        "SetRequire called with conflicting versions for path x.y/b (v1.0.0 and v1.1.0)"
    );
    assert_eq!(file, File::parse("go.mod", text).unwrap());
}

/// A path and a version as an edit takes them.
fn module<'a>(path: &'a [u8], version: &'a [u8]) -> ModuleAt<'a> {
    ModuleAt { path, version }
}

/// Makes the edit `op` to `file`: its name and its arguments, as
/// `tools/gofixtures -edits` writes them.
fn apply(file: &mut File, op: &[Vec<u8>]) -> Result<(), Conflict> {
    let (name, args) = op.split_first().unwrap();
    match name.as_slice() {
        b"drop" => file.drop_require(&args[0]),
        b"replace" => {
            for [old, old_version, new, new_version] in args.as_chunks().0 {
                file.add_replace(module(old, old_version), module(new, new_version));
            }
        }
        _ => {
            let threes = args.as_chunks().0.iter();
            let wanted: Vec<Requirement<'_>> = threes
                .map(|[path, version, indirect]| Requirement {
                    module: module(path, version),
                    indirect: indirect == b"true",
                })
                .collect();
            file.set_require(&wanted)?;
        }
    }
    if name != b"set" {
        file.cleanup();
    }
    Ok(())
}

/// Writes one directive: its values, and the tokens of its line.
fn directive(out: &mut String, file: &FileSyntax, name: &str, values: &[&[u8]], id: LineId) {
    out.push_str(name);
    for value in values {
        write!(out, " {}", quote_bytes(value)).unwrap();
    }
    out.push_str(" |");
    tokens(out, file, file.line(id).unwrap().tokens);
    out.push('\n');
}

/// Writes every directive of `parsed`. The requirements are in the order
/// of their text: Go has new ones in the order of a map.
fn directives(out: &mut String, parsed: &File) {
    let file = &parsed.syntax;
    let text = |text: Text| file.text(text);
    let singles = [
        ("module", parsed.module.as_slice()),
        ("go", parsed.go.as_slice()),
        ("toolchain", parsed.toolchain.as_slice()),
    ];
    for (name, entries) in singles {
        for entry in entries {
            directive(out, file, name, &[text(entry.value)], entry.syntax);
        }
    }
    for one in &parsed.godebugs {
        directive(
            out,
            file,
            "godebug",
            &[text(one.key), text(one.value)],
            one.syntax,
        );
    }
    let mut requires: Vec<String> = Vec::new();
    for one in &parsed.requires {
        let indirect: &[u8] = if one.indirect { b"true" } else { b"false" };
        let values = [text(one.module.path), text(one.module.version), indirect];
        let mut line = String::new();
        directive(&mut line, file, "require", &values, one.syntax);
        requires.push(line);
    }
    requires.sort();
    out.push_str(&requires.concat());
    for one in &parsed.excludes {
        let values = [text(one.module.path), text(one.module.version)];
        directive(out, file, "exclude", &values, one.syntax);
    }
    for one in &parsed.replaces {
        let values = [one.old.path, one.old.version, one.new.path, one.new.version].map(text);
        directive(out, file, "replace", &values, one.syntax);
    }
    for one in &parsed.retracts {
        directive(
            out,
            file,
            "retract",
            &[text(one.low), text(one.high)],
            one.syntax,
        );
    }
    for (name, entries) in [("tool", &parsed.tools), ("ignore", &parsed.ignores)] {
        for entry in entries {
            directive(out, file, name, &[text(entry.value)], entry.syntax);
        }
    }
}

/// What a file is after some edits, in the form that `tools/gofixtures
/// -edits` writes for Go. The question is the edits on one line and then
/// the text. The fields of an edit are quoted and separated by tabs, and
/// a bare `;` is between two edits.
fn dump(question: &[u8]) -> String {
    let cut = question.iter().position(|&byte| byte == b'\n').unwrap();
    let (head, text) = question.split_at(cut);
    let fields: Vec<&[u8]> = head.split(|&byte| byte == b'\t').collect();
    let mut file = File::parse("go.mod", &text[1..]).unwrap();
    for op in fields.split(|&field| field == b";") {
        let unquoted = op.iter().map(|field| unquote_bytes(field).unwrap());
        let op: Vec<Vec<u8>> = unquoted.map(Cow::into_owned).collect();
        if apply(&mut file, &op).is_err() {
            return "panic".to_owned();
        }
    }
    let mut out = String::new();
    directives(&mut out, &file);
    tree(&mut out, &file.syntax, false);
    out
}

/// The edits of each question of `edits.tsv` leave the file that Go
/// 1.27.0 with x/mod v0.41.0 left: the same directives on the same
/// lines, the same tree and the same formatted file. The questions are
/// those of the seeds of `tools/gofixtures -edits`: one edit of each
/// kind and some edits one after another for each file, and the
/// questions written out there by hand.
#[test]
fn the_seeds_are_edited_as_go_edits_them() {
    compare_seeds(include_bytes!("edits.tsv"), dump, 187);
}

/// With `GOMODFILE_EDITS` naming the file that `tools/gofixtures -edits`
/// writes, every edit there leaves the file that Go left too.
#[test]
fn edits_agree_with_go() {
    compare_recorded("GOMODFILE_EDITS", dump);
}
