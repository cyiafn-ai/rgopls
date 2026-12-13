//! Tests of the checks of a view's packages with texts and lists of
//! packages made up here: what stands and what is checked again and
//! what is declined. The recorded sessions of the server show the
//! same for whole packages.

mod imports;
mod inspect;
mod places;

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::slice;
use std::sync::Arc;

use protocol::Range;

use super::{Finding, Request, SPARE, Stamp, Texts, Typed, go_version};
use crate::golang::File;
use crate::load::Module;
use crate::metadata::{Graph, Id, Import, ImportPath, Package, Uri};
use crate::views::ViewType;

/// The texts of the files, each with the number of its last change.
#[derive(Default)]
struct World {
    files: HashMap<String, Written>,
    changes: u64,
    /// Whether the files are on disk and not open in an editor.
    closed: bool,
    /// The files the checks asked for, parsed, in order.
    parsed: RefCell<Vec<String>>,
}

/// The text of a file and the number of the change that wrote it.
#[derive(Clone)]
struct Written {
    text: Vec<u8>,
    change: u64,
}

impl World {
    /// The file `uri` gets the text `text`.
    fn write(&mut self, uri: &str, text: &str) {
        self.changes += 1;
        let written = Written {
            text: text.as_bytes().to_vec(),
            change: self.changes,
        };
        self.files.insert(uri.to_owned(), written);
    }
}

impl Texts for World {
    fn read(&self, uri: &str) -> Option<Cow<'_, [u8]>> {
        let written = self.files.get(uri)?;
        Some(Cow::Borrowed(&*written.text))
    }

    fn parsed(&self, uri: &str) -> Option<Arc<File>> {
        self.parsed.borrow_mut().push(uri.to_owned());
        Some(Arc::new(File::parse(&self.files.get(uri)?.text)))
    }

    fn stamp(&self, uri: &str) -> Stamp {
        let change = self.files.get(uri).map_or(0, |written| written.change);
        if self.closed {
            Stamp::Disk(change)
        } else {
            Stamp::Open(change)
        }
    }
}

/// The package `id` with the file `file`, which imports the packages
/// `imports` by their IDs.
fn package(id: &str, file: &str, imports: &[&str]) -> Package {
    let import = |to: &&str| Import {
        path: ImportPath::from(*to),
        to: Some(Id::from(*to)),
    };
    Package {
        name: id.rsplit('/').next().unwrap_or(id).to_owned(),
        deps_by_imp_path: imports.iter().map(import).collect(),
        ..Package::plain(id, "", &[file])
    }
}

const SUB: &str = "file:///m/sub/s.go";
const USE: &str = "file:///m/use/u.go";

/// A package and one that imports it and uses it wrongly twice.
fn pair() -> (Graph, World) {
    let packages = vec![
        package("m/sub", SUB, &[]),
        package("m/use", USE, &["m/sub"]),
    ];
    let mut world = World::default();
    world.write(
        SUB,
        "package sub\n\nfunc Twice(n int) int { return n + n }\n\nvar Name = \"sub\"\n",
    );
    world.write(
        USE,
        "package use\n\nimport \"m/sub\"\n\nfunc U() string { return sub.Twice(sub.Name) }\n",
    );
    (Graph::default().with(packages), world)
}

/// A request about the packages of `graph` in a view of a module.
const fn request(graph: &Graph) -> Request<'_> {
    Request {
        graph,
        kind: ViewType::GoMod,
        release: 27,
        related: false,
    }
}

/// What is wrong with the packages `ids` of `graph` in a view of a
/// module, each finding as its range and its words.
fn found(
    typed: &mut Typed,
    graph: &Graph,
    world: &World,
    ids: &[&str],
) -> Vec<Option<Vec<String>>> {
    let ids: Vec<Id> = ids.iter().map(|id| Id::from(*id)).collect();
    let ids: Vec<&Id> = ids.iter().collect();
    let said = |finding: &Finding| {
        let Range { start, end } = finding.range;
        let place = [start.line, start.character, end.line, end.character].map(|n| n.to_string());
        format!("{} {}", place.join(":"), finding.message)
    };
    let found = typed.diagnose(request(graph), world, &ids);
    found
        .into_iter()
        .map(|findings| findings.map(|findings| findings.iter().map(said).collect()))
        .collect()
}

/// What gopls says of the importing package of `pair`, in the order
/// the checker finds it.
const MISUSED: [&str; 2] = [
    "4:35:4:43 cannot use sub.Name (variable of type string) as int value in argument to sub.Twice",
    "4:25:4:44 cannot use sub.Twice(sub.Name) (value of type int) as string value in return statement",
];

/// A package is checked with the packages it imports, and what is
/// wrong with it is told in its own file.
#[test]
fn a_package_is_checked_with_what_it_imports() {
    let (graph, world) = pair();
    let mut typed = Typed::default();
    let got = found(&mut typed, &graph, &world, &["m/use", "m/sub"]);
    let misused = MISUSED.map(str::to_owned).to_vec();
    assert_eq!(got, [Some(misused), Some(vec![])]);
    assert_eq!(typed.checks, 2);
}

/// A check takes each file as its texts give it parsed, once, so that
/// texts that keep what they parsed are parsed once for the check and
/// for the requests after it.
#[test]
fn a_check_asks_for_each_file_parsed_once() {
    let (graph, world) = pair();
    let mut typed = Typed::default();
    found(&mut typed, &graph, &world, &["m/use"]);
    assert_eq!(*world.parsed.borrow(), [SUB, USE]);
    found(&mut typed, &graph, &world, &["m/use", "m/sub"]);
    assert_eq!(world.parsed.borrow().len(), 2);
}

/// A check stands while the texts it read and the list of its package
/// are the same: asked again, nothing is checked. A new text of a
/// file has its package checked again and those that import it, and
/// no other. So does a package that the `go` command lists anew.
#[test]
fn a_check_stands_until_what_it_read_changes() {
    let (graph, mut world) = pair();
    let mut typed = Typed::default();
    let both = ["m/use", "m/sub"];
    let first = found(&mut typed, &graph, &world, &both);
    assert_eq!(found(&mut typed, &graph, &world, &both), first);
    assert_eq!(typed.checks, 2);
    // The importing package alone.
    world.write(USE, "package use\n\nimport \"m/sub\"\n\nvar _ = sub.Name\n");
    let mended = [Some(vec![]), Some(vec![])];
    assert_eq!(found(&mut typed, &graph, &world, &both), mended);
    assert_eq!(typed.checks, 3);
    // The imported one, and with it the one that imports it.
    world.write(SUB, "package sub\n");
    let got = found(&mut typed, &graph, &world, &["m/use"]);
    let gone = "4:12:4:16 undefined: sub.Name".to_owned();
    assert_eq!(got, [Some(vec![gone.clone()])]);
    assert_eq!(typed.checks, 5);
    // The same packages, listed again.
    let again = graph.with(vec![package("m/sub", SUB, &[])]);
    let got = found(&mut typed, &again, &world, &["m/use"]);
    assert_eq!(got, [Some(vec![gone])]);
    assert_eq!(typed.checks, 7);
}

/// The packages of checks that no longer stand stay in the store,
/// and a store that mostly holds such is given up: however often a
/// file changes, the store keeps few packages, and the answers stay
/// the same.
#[test]
fn a_store_of_dead_packages_is_given_up() {
    let (graph, mut world) = pair();
    let mut typed = Typed::default();
    let misused = Some(MISUSED.map(str::to_owned).to_vec());
    for round in 0..4 * SPARE {
        let text = format!(
            "package sub\n\nfunc Twice(n int) int {{ return n }}\n\nvar Name = \"{round}\"\n"
        );
        world.write(SUB, &text);
        let got = found(&mut typed, &graph, &world, &["m/use"]);
        assert_eq!(got, slice::from_ref(&misused), "{round}");
        assert!(typed.dead <= typed.done.len() + SPARE + 2, "{round}");
    }
}

/// A text Go's checker panics on: a conversion to a pointer to an
/// alias whose declaration is not read to its end.
const BAD_TEXT: &str =
    "package bad\n\ntype T = A\ntype A = [nil + (*T)(a)]V\ntype V int\nvar a []int\n";

/// Where Go's checker panics, the package has no answer, and those
/// that import it have none. Every other package is checked, whether
/// its turn comes before or after, and the package is not looked at
/// again until it changes.
#[test]
fn a_package_go_panics_on_does_not_take_the_others_with_it() {
    const BAD: &str = "file:///m/bad/b.go";
    const FINE: &str = "file:///m/fine/f.go";
    let packages = vec![
        package("m/bad", BAD, &[]),
        package("m/fine", FINE, &[]),
        package("m/use", USE, &["m/bad", "m/fine"]),
    ];
    let graph = Graph::default().with(packages);
    let mut world = World::default();
    world.write(BAD, BAD_TEXT);
    world.write(FINE, "package fine\n\nvar A int = \"a\"\n");
    world.write(
        USE,
        "package use\n\nimport (\n\t_ \"m/bad\"\n\t_ \"m/fine\"\n)\n",
    );
    let wrong =
        "2:12:2:15 cannot use \"a\" (untyped string constant) as int value in variable declaration";
    let wrong = Some(vec![wrong.to_owned()]);
    for ids in [
        ["m/bad", "m/fine", "m/use"],
        ["m/use", "m/fine", "m/bad"],
        ["m/fine", "m/use", "m/bad"],
    ] {
        let mut typed = Typed::default();
        let got = found(&mut typed, &graph, &world, &ids);
        let want = ids.map(|id| if id == "m/fine" { wrong.clone() } else { None });
        assert_eq!(got, want, "{ids:?}");
        let checks = typed.checks;
        assert_eq!(found(&mut typed, &graph, &world, &ids), want, "{ids:?}");
        let again = typed.checks - checks;
        assert!(again <= 2, "{ids:?} {again}");
        // Mended, it is checked again and with it the one that
        // imports it.
        let mut world = World {
            files: world.files.clone(),
            changes: world.changes,
            ..World::default()
        };
        world.write(BAD, "package bad\n");
        let got = found(&mut typed, &graph, &world, &ids);
        let want = ids.map(|id| {
            if id == "m/fine" {
                wrong.clone()
            } else {
                Some(vec![])
            }
        });
        assert_eq!(got, want, "{ids:?}");
    }
}

/// A package is not checked, and so has no answer, when a file of it
/// cannot be read, when it has no file, when it imports `C`, which
/// the checker does not check yet, when it imports a package
/// that is not checked, and when the first syntax error of a file is
/// where a line directive names a file, which is where gopls then
/// looks for the place of the error. A package that imports itself
/// through another is answered, and so is one with a line directive
/// in a file that parses or after the error.
#[test]
fn what_cannot_be_checked_has_no_answer() {
    let (graph, mut world) = pair();
    let cgo = "package c\n\nimport \"C\"\n";
    world.write("file:///m/c/c.go", cgo);
    world.write("file:///m/d/d.go", "package d\n\nimport _ \"m/c\"\n");
    world.write("file:///m/r/r.go", "package r\n\nimport _ \"m/q\"\n");
    world.write("file:///m/q/q.go", "package q\n\nimport _ \"m/r\"\n");
    world.write(
        "file:///m/l/l.go",
        "package l\n\n//line o.go:9\nvar x = (\n",
    );
    // The directive comes after the error, or the file parses.
    let after = "package k\n\nvar y = )\n\n//line o.go:9\nvar x = 1\n";
    world.write("file:///m/k/k.go", after);
    world.write(
        "file:///m/k/j.go",
        "package k\n\n//line o.go:9\nvar z = 1\n",
    );
    let mut c = package("m/c", "file:///m/c/c.go", &[]);
    c.deps_by_imp_path = vec![Import {
        path: ImportPath::from("C"),
        to: None,
    }];
    let graph = graph.with(vec![
        package("m/gone", "file:///m/gone/g.go", &[]),
        Package::plain("m/empty", "", &[]),
        c,
        package("m/d", "file:///m/d/d.go", &["m/c"]),
        package("m/r", "file:///m/r/r.go", &["m/q"]),
        package("m/q", "file:///m/q/q.go", &["m/r"]),
        package("m/l", "file:///m/l/l.go", &[]),
        Package {
            name: "k".into(),
            ..Package::plain("m/k", "", &["file:///m/k/k.go", "file:///m/k/j.go"])
        },
    ]);
    let mut typed = Typed::default();
    let ids = [
        "m/gone", "m/empty", "m/c", "m/d", "m/l", "m/sub", "m/r", "m/q", "m/k",
    ];
    let got = found(&mut typed, &graph, &world, &ids);
    let answered: Vec<bool> = got.iter().map(Option::is_some).collect();
    let want = [false, false, false, false, false, true, true, true, true];
    assert_eq!(answered, want);
}

/// gopls reads the assembly files of a package when it checks it, so
/// a package with one that cannot be read has no answer. Once the
/// file is there the package is checked again and answered.
#[test]
fn a_package_whose_assembly_cannot_be_read_has_no_answer() {
    let (graph, mut world) = pair();
    let assembly = "file:///m/sub/s.s";
    let sub = Package {
        asm_files: vec![Uri::of(&Arc::from(assembly))],
        ..package("m/sub", SUB, &[])
    };
    let graph = graph.with(vec![sub]);
    let mut typed = Typed::default();
    assert_eq!(found(&mut typed, &graph, &world, &["m/sub"]), [None]);
    world.write(assembly, "TEXT ·f(SB)\n");
    let got = found(&mut typed, &graph, &world, &["m/sub"]);
    assert_eq!(got, [Some(vec![])]);
}

/// A package is checked at the Go version of its module, or at that
/// of the `go` command when the module names none or there is no
/// module, and at the newest when gopls does not take the version:
/// one that is no plain version, or one newer than its own Go.
#[test]
fn a_package_is_checked_at_the_go_version_of_its_module() {
    let cases = [
        (Some("1.20"), "go1.20"),
        (Some("1.27"), "go1.27"),
        (Some("1.27.3"), "go1.27.3"),
        (Some("1"), "go1"),
        (Some(""), "go1.26"),
        (None, "go1.26"),
        (Some("1.28"), ""),
        (Some("1.99"), ""),
        (Some("2"), ""),
        (Some("1.21rc1"), ""),
        (Some("1.021"), ""),
        (Some("1.2.3.4"), ""),
        (Some("1."), ""),
        (Some("01.2"), ""),
        (Some("1.0"), "go1.0"),
    ];
    for (named, want) in cases {
        let mut package = Package::plain("p", "", &[]);
        package.module = named.map(|version| {
            Arc::new(Module {
                path: "m".into(),
                version: String::new(),
                replace: None,
                dir: "/m".into(),
                go_mod: "/m/go.mod".into(),
                go_version: version.into(),
            })
        });
        assert_eq!(go_version(&package, 26), want, "{named:?}");
    }
}
