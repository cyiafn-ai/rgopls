//! What no record shows of imports: a check without an importer, also
//! of package `unsafe`, an importer that gives a package before it is
//! checked to its end, how often an importer is asked, where a second
//! package stands in the row of positions, and the package name of
//! each import spec.

use std::sync::atomic::{AtomicUsize, Ordering};

use gosyntax::ast::{Id, ImportSpec, Node, Spec, Tree};
use gosyntax::parser::{Mode, Parsed, parse_file};
use gotypes::{ObjKind, PkgId, Store, new_package};

use super::deep::nodes;
use crate::{Checked, Config, Importer, Source, check};

/// An importer that knows the package at the path `q` alone, and
/// counts how often it is asked.
#[derive(Debug)]
struct One {
    /// The package at `q`.
    pkg: PkgId,
    /// How often the checker asked.
    asked: AtomicUsize,
}

impl One {
    /// An importer that gives `pkg` for `q`.
    const fn of(pkg: PkgId) -> Self {
        let asked = AtomicUsize::new(0);
        Self { pkg, asked }
    }
}

impl Importer for One {
    fn import(&self, _: &mut Store, path: &str, dir: &str) -> Result<PkgId, String> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        if path == "q" {
            Ok(self.pkg)
        } else {
            Err(format!("nothing in {dir}"))
        }
    }
}

/// The trees of the files `files`, each a name and a text.
fn parsed(files: &[(&str, &str)]) -> Vec<Parsed> {
    let texts = files.iter();
    texts
        .map(|(_, text)| parse_file(text.as_bytes(), Mode::ALL_ERRORS))
        .collect()
}

/// Checks the package of `files`, each a name and a text, at `path`
/// into `store`, with the importer `importer` if there is one.
fn check_into(
    store: &mut Store,
    importer: Option<&dyn Importer>,
    path: &str,
    files: &[(&str, &str)],
) -> Checked {
    let conf = Config {
        importer,
        ..Config::default()
    };
    check_as(store, &conf, path, files)
}

/// Checks the package of `files`, each a name and a text, at `path`
/// into `store` as `conf` says.
fn check_as(store: &mut Store, conf: &Config<'_>, path: &str, files: &[(&str, &str)]) -> Checked {
    let parsed = parsed(files);
    let sources = files.iter().zip(&parsed);
    let sources: Vec<Source<'_>> = sources
        .map(|(&(name, text), parsed)| Source {
            name,
            src: text.as_bytes(),
            parsed,
        })
        .collect();
    check(store, conf, path, &sources).unwrap()
}

/// The messages of the errors of `checked`.
fn messages(checked: &Checked) -> Vec<&str> {
    let errors = checked.errors.iter();
    errors.map(|error| error.msg.as_str()).collect()
}

/// The import specs of `tree`, in the order of the source.
fn specs(tree: &Tree) -> Vec<Id<ImportSpec>> {
    let import = |node| {
        if let Node::Spec(spec) = node
            && let Spec::Import(spec) = spec.kind()
        {
            Some(spec)
        } else {
            None
        }
    };
    nodes(tree).into_iter().filter_map(import).collect()
}

/// The package `q` that the tests import.
const Q: &str = "package q\n\nconst C = 1\n\nfunc F() {}\n";

/// A package that is given a name keeps it, as the package handed to
/// Go's `NewChecker` does: a file of another name is an error and is
/// left out, the first file too, and a package whose files all have
/// another name is imported by the name it was given.
#[test]
fn a_package_that_is_given_a_name_keeps_it() {
    let mut store = Store::new();
    let named = Config {
        name: "q",
        ..Config::default()
    };
    let files = [
        (
            "a.go",
            "package other

const C = \"a\"
",
        ),
        (
            "b.go",
            "package q

const D = 1
",
        ),
        (
            "c.go",
            "package _

const E = 1
",
        ),
    ];
    let checked = check_as(&mut store, &named, "q", &files);
    assert_eq!(
        messages(&checked),
        [
            "package other; expected package q",
            "package _; expected package q"
        ]
    );
    let known = One::of(checked.pkg);
    let user = (
        "p.go",
        "package p

import \"q\"

var _ = q.D

var _ = q.C
",
    );
    let checked = check_into(&mut store, Some(&known), "p", &[user]);
    assert_eq!(messages(&checked), ["undefined: q.C"]);
    // Without a file of its name the package is empty and named.
    let empty = check_as(&mut store, &named, "q", &files[..1]);
    assert_eq!(messages(&empty), ["package other; expected package q"]);
    let known = One::of(empty.pkg);
    let checked = check_into(&mut store, Some(&known), "p", &[user]);
    assert_eq!(messages(&checked), ["undefined: q.D", "undefined: q.C"]);
}

#[test]
fn without_an_importer_every_import_fails() {
    let mut store = Store::new();
    let file = ("a.go", "package p\n\nimport \"q\"\n\nvar _ = q.C\n");
    let checked = check_into(&mut store, None, "p", &[file]);
    assert_eq!(
        messages(&checked),
        ["could not import q (Config.Importer not installed)"]
    );
}

#[test]
fn package_unsafe_comes_from_the_importer_like_any_other() {
    let mut store = Store::new();
    let file = (
        "a.go",
        "package p\n\nimport \"unsafe\"\n\nconst c = unsafe.Sizeof(0)\n",
    );
    let checked = check_into(&mut store, None, "p", &[file]);
    assert_eq!(
        messages(&checked),
        ["could not import unsafe (Config.Importer not installed)"]
    );
    // The package of the universe is the one to give, at any path.
    let importer = One::of(store.universe.unsafe_pkg);
    let file = (
        "a.go",
        "package p\n\nimport \"q\"\n\nvar _ [unsafe.Sizeof(int32(0))]int = [4]int{}\n",
    );
    let checked = check_into(&mut store, Some(&importer), "p2", &[file]);
    assert_eq!(messages(&checked), [""; 0]);
}

#[test]
fn a_package_that_is_not_checked_to_its_end_is_not_imported() {
    let mut store = Store::new();
    let unfinished = new_package(&mut store, "q", "q");
    let importer = One::of(unfinished);
    let files = [
        ("a.go", "package p\n\nimport \"q\"\n\nvar _ = q.C\n"),
        ("b.go", "package p\n\nimport \"q\"\n"),
    ];
    let checked = check_into(&mut store, Some(&importer), "p", &files);
    assert_eq!(messages(&checked), ["undefined: q"]);
    // Nothing is kept of such a package, so the second file asks again.
    assert_eq!(importer.asked.load(Ordering::Relaxed), 2);
    let imports = store.packages.get(checked.pkg).unwrap().imports.len();
    assert_eq!(imports, 0);
}

#[test]
fn a_package_with_the_blank_name_is_not_imported() {
    let mut store = Store::new();
    let blank = new_package(&mut store, "q", "_");
    store.packages.get_mut(blank).unwrap().complete = true;
    let importer = One::of(blank);
    let file = ("a.go", "package p\n\nimport \"q\"\n\nvar _ = q.C\n");
    let checked = check_into(&mut store, Some(&importer), "p", &[file]);
    assert_eq!(
        messages(&checked),
        ["could not import q (invalid package name: \"_\")"]
    );
}

#[test]
fn the_importer_is_asked_once_for_a_path_and_a_directory() {
    let mut store = Store::new();
    let q = check_into(&mut store, None, "q", &[("q.go", Q)]);
    let importer = One::of(q.pkg);
    let uses = "package p\n\nimport \"q\"\nimport \"gone\"\n\nfunc init() { q.F() }\n";
    let files = [("d/a.go", uses), ("d/b.go", uses), ("e/c.go", uses)];
    let checked = check_into(&mut store, Some(&importer), "p", &files);
    assert_eq!(
        messages(&checked),
        [
            "could not import gone (nothing in d)",
            "could not import gone (nothing in e)"
        ]
    );
    assert_eq!(importer.asked.load(Ordering::Relaxed), 4);
    let package = store.packages.get(checked.pkg).unwrap();
    assert_eq!(package.imports.first(), Some(&q.pkg));
    assert_eq!(package.imports.len(), 3);
}

#[test]
fn a_second_package_stands_behind_the_first_in_the_row_of_positions() {
    let mut store = Store::new();
    let q = check_into(&mut store, None, "q", &[("q.go", Q), ("r.go", Q)]);
    let after_q = u32::try_from(2 * (Q.len() + 1)).unwrap();
    assert_eq!((q.base, store.next_pos), (0, after_q));
    let importer = One::of(q.pkg);
    let text = "package p\n\nimport . \"q\"\n\nconst C = 2\n";
    let checked = check_into(&mut store, Some(&importer), "p", &[("a.go", text)]);
    let after_p = after_q + u32::try_from(text.len() + 1).unwrap();
    assert_eq!((checked.base, store.next_pos), (after_q, after_p));
    let empty = check(&mut store, &Config::default(), "e", &[]).unwrap();
    assert_eq!((empty.base, store.next_pos), (after_p, after_p));
    let places = checked.errors.iter();
    let places: Vec<(&str, bool)> = places
        .map(|error| {
            let at = u32::try_from(error.pos.offset()).unwrap();
            (error.msg.as_str(), at > checked.base)
        })
        .collect();
    assert_eq!(
        places,
        [
            (
                "C already declared through dot-import of package q (\"q\")",
                true
            ),
            ("\tother declaration of C", false),
            ("\"q\" imported and not used", true),
        ]
    );
}

#[test]
fn every_import_that_is_declared_has_its_package_name() {
    let mut store = Store::new();
    let q = check_into(&mut store, None, "q", &[("q.go", Q)]);
    let importer = One::of(q.pkg);
    let text = "package p\n\nimport (\n\t\"q\"\n\tother \"q\"\n\t. \"q\"\n\t_ \"q\"\n\t\"a b\"\n\tinit \"q\"\n\t\"gone\"\n)\n";
    let file = ("a.go", text);
    let parsed = parsed(&[file]);
    let checked = check_into(&mut store, Some(&importer), "p", &[file]);
    let info = checked.files.first().unwrap();
    let specs = specs(&parsed.first().unwrap().tree);
    let name = |spec| {
        let object = store.objects.get(info.import(spec)?)?;
        let ObjKind::PkgName { imported } = object.kind else {
            return None;
        };
        assert_eq!(object.pkg, Some(checked.pkg));
        // As in Go, the name is seen in the whole file.
        assert!(!object.scope_pos.is_valid());
        let whose = if imported == q.pkg {
            "of q"
        } else {
            "of another"
        };
        Some(format!("{} {whose}", store.names.get(object.name)))
    };
    let names: Vec<String> = specs
        .into_iter()
        .map(name)
        .map(Option::unwrap_or_default)
        .collect();
    assert_eq!(
        names,
        [
            "q of q",
            "other of q",
            ". of q",
            "_ of q",
            "",
            "",
            "gone of another"
        ]
    );
}

/// An importer that checks the package `q` when it is asked for it.
#[derive(Debug)]
struct Lazy;

impl Importer for Lazy {
    fn import(&self, store: &mut Store, path: &str, _: &str) -> Result<PkgId, String> {
        Ok(check_into(store, None, path, &[("q.go", Q)]).pkg)
    }
}

#[test]
fn an_importer_may_check_the_package_when_it_is_asked() {
    let text = "package p\n\nimport \"q\"\n\ntype J interface{ m() int }\n\ntype I interface {\n\tm()\n\tJ\n}\n\nvar _ = q.C + q.D\n";
    let file = [("a.go", text)];
    let mut store = Store::new();
    let q = check_into(&mut store, None, "q", &[("q.go", Q)]);
    let before = check_into(&mut store, Some(&One::of(q.pkg)), "p", &file);
    let mut store = Store::new();
    let meanwhile = check_into(&mut store, Some(&Lazy), "p", &file);
    assert_eq!(messages(&meanwhile), messages(&before));
    assert_eq!(messages(&meanwhile).len(), 3, "{:?}", messages(&meanwhile));
    let after_p = u32::try_from(text.len() + 1).unwrap();
    let after_q = after_p + u32::try_from(Q.len() + 1).unwrap();
    assert_eq!((meanwhile.base, store.next_pos), (0, after_q));
}
