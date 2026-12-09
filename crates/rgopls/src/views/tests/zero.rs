//! gopls's `TestZeroConfigAlgorithm`, case for case and in its order.
//!
//! Upstream writes each tree to disk and asks the `go` command for the
//! environment of each folder. Here the tree is in memory under `/w`
//! and the environment is the one a Linux machine with nothing set
//! gives, so the cases need no `go` command.

use protocol::uri_from_path;

use super::super::{Build, Folder, GoEnv, ViewType, Workspace};
use super::memory::Memory;
use crate::settings::Settings;

const MOD_A: &str = "module golang.org/a\ngo 1.18\n";
const MOD_B: &str = "module golang.org/b\ngo 1.18\n";
const MOD_C: &str = "module golang.org/c\ngo 1.18\n";
const USE_BOTH: &str = "go 1.18\nuse (\n\t./a\n\t./b\n)\n";
const NESTED_REPLACE: &str =
    "module golang.org/a\n require golang.org/b v1.2.3\nreplace example.com/b => ./b";
const PARENT_REPLACE: &str =
    "module golang.org/b\ngo 1.18\nrequire golang.org/a v1.2.3\nreplace golang.org/a => ../";
const TWO_REPLACED: &str = "
module golang.org/root

require (
	golang.org/a v1.2.3
	golang.org/b v1.2.3
	golang.org/c v1.2.3
)

replace (
	golang.org/b => ./b
	golang.org/c => ./c
	// Note: d is not replaced
)
";

/// What upstream sets for a folder.
#[derive(Clone, Copy)]
enum Set {
    /// Nothing.
    Nothing,
    /// `includeReplaceInWorkspace`, on or off.
    Replace(bool),
    /// `GOPATH` is the tree, and `GO111MODULE` is not set.
    GopathIsTheTree,
    /// `GOWORK` is the file `nested/go.work` of the tree.
    GoworkIsNested,
}

/// A view as upstream's test sums one up: its type, its root in the
/// tree and what it adds to the environment.
type Summary = (ViewType, &'static str, &'static [&'static str]);

/// A view as the test compares it: its type, the URI of its root and
/// what it adds to the environment.
type Seen = (ViewType, String, Vec<String>);

/// One case of upstream's table.
struct Case {
    name: &'static str,
    files: &'static [(&'static str, &'static str)],
    folders: &'static [(&'static str, Set)],
    open: &'static [&'static str],
    want: &'static [Summary],
}

const WHOLE: &[(&str, Set)] = &[(".", Set::Nothing)];
const A_AND_B: &[(&str, &str)] = &[
    ("a/go.mod", MOD_A),
    ("a/a.go", "package a"),
    ("b/go.mod", MOD_B),
    ("b/b.go", "package b"),
];
const BOTH_OPEN: &[&str] = &["a/a.go", "b/b.go"];

const CASES: &[Case] = &[
    Case {
        name: "basic go.work workspace",
        files: &[
            ("go.work", USE_BOTH),
            ("a/go.mod", MOD_A),
            ("b/go.mod", MOD_B),
        ],
        folders: WHOLE,
        open: &[],
        want: &[(ViewType::GoWork, ".", &[])],
    },
    Case {
        name: "basic go.mod workspace",
        files: &[("go.mod", MOD_A)],
        folders: WHOLE,
        open: &[],
        want: &[(ViewType::GoMod, ".", &[])],
    },
    Case {
        name: "basic GOPATH workspace",
        files: &[
            ("src/golang.org/a/a.go", "package a"),
            ("src/golang.org/b/b.go", "package b"),
        ],
        folders: &[("src", Set::GopathIsTheTree)],
        open: &["src/golang.org/a//a.go", "src/golang.org/b/b.go"],
        want: &[(ViewType::Gopath, "src", &[])],
    },
    Case {
        name: "basic AdHoc workspace",
        files: &[("foo.go", "package foo")],
        folders: WHOLE,
        open: &[],
        want: &[(ViewType::AdHoc, ".", &[])],
    },
    Case {
        name: "multi-folder workspace",
        files: &[("a/go.mod", MOD_A), ("b/go.mod", MOD_B)],
        folders: &[("a", Set::Nothing), ("b", Set::Nothing)],
        open: &[],
        want: &[(ViewType::GoMod, "a", &[]), (ViewType::GoMod, "b", &[])],
    },
    Case {
        name: "multi-module workspace",
        files: &[("a/go.mod", MOD_A), ("b/go.mod", MOD_B)],
        folders: WHOLE,
        open: &[],
        want: &[(ViewType::AdHoc, ".", &[])],
    },
    Case {
        name: "zero-config open module",
        files: A_AND_B,
        folders: WHOLE,
        open: &["a/a.go"],
        want: &[(ViewType::AdHoc, ".", &[]), (ViewType::GoMod, "a", &[])],
    },
    Case {
        name: "zero-config open modules",
        files: A_AND_B,
        folders: WHOLE,
        open: BOTH_OPEN,
        want: &[
            (ViewType::AdHoc, ".", &[]),
            (ViewType::GoMod, "a", &[]),
            (ViewType::GoMod, "b", &[]),
        ],
    },
    Case {
        name: "unified workspace",
        files: &[
            ("go.work", USE_BOTH),
            ("a/go.mod", MOD_A),
            ("a/a.go", "package a"),
            ("b/go.mod", MOD_B),
            ("b/b.go", "package b"),
        ],
        folders: WHOLE,
        open: BOTH_OPEN,
        want: &[(ViewType::GoWork, ".", &[])],
    },
    Case {
        name: "go.work from env",
        files: &[
            ("nested/go.work", "go 1.18\nuse (\n\t../a\n\t../b\n)\n"),
            ("a/go.mod", MOD_A),
            ("a/a.go", "package a"),
            ("b/go.mod", MOD_B),
            ("b/b.go", "package b"),
        ],
        folders: &[(".", Set::GoworkIsNested)],
        open: BOTH_OPEN,
        want: &[(ViewType::GoWork, ".", &[])],
    },
    Case {
        name: "independent module view",
        files: &[
            ("go.work", "go 1.18\nuse (\n\t./a\n)\n"),
            ("a/go.mod", MOD_A),
            ("a/a.go", "package a"),
            ("b/go.mod", MOD_A),
            ("b/b.go", "package b"),
        ],
        folders: WHOLE,
        open: BOTH_OPEN,
        want: &[
            (ViewType::GoWork, ".", &[]),
            (ViewType::GoMod, "b", &["GOWORK=off"]),
        ],
    },
    Case {
        name: "multiple go.work",
        files: &[
            ("go.work", USE_BOTH),
            ("a/go.mod", MOD_A),
            ("a/a.go", "package a"),
            ("b/go.work", "go 1.18\nuse (\n\t.\n\t./c\n)\n"),
            ("b/go.mod", MOD_B),
            ("b/b.go", "package b"),
            ("b/c/go.mod", MOD_C),
        ],
        folders: WHOLE,
        open: &["a/a.go", "b/b.go", "b/c/c.go"],
        want: &[(ViewType::GoWork, ".", &[]), (ViewType::GoWork, "b", &[])],
    },
    Case {
        name: "multiple go.work, c unused",
        files: &[
            ("go.work", USE_BOTH),
            ("a/go.mod", MOD_A),
            ("a/a.go", "package a"),
            ("b/go.work", "go 1.18\nuse (\n\t.\n)\n"),
            ("b/go.mod", MOD_B),
            ("b/b.go", "package b"),
            ("b/c/go.mod", MOD_C),
        ],
        folders: WHOLE,
        open: &["a/a.go", "b/b.go", "b/c/c.go"],
        want: &[
            (ViewType::GoWork, ".", &[]),
            (ViewType::GoMod, "b/c", &["GOWORK=off"]),
        ],
    },
    Case {
        name: "go.mod with nested replace",
        files: &[
            ("go.mod", NESTED_REPLACE),
            ("a.go", "package a"),
            ("b/go.mod", MOD_B),
            ("b/b.go", "package b"),
        ],
        folders: &[(".", Set::Replace(true))],
        open: BOTH_OPEN,
        want: &[(ViewType::GoMod, ".", &[])],
    },
    Case {
        name: "go.mod with parent replace, parent folder",
        files: &[
            ("go.mod", "module golang.org/a"),
            ("a.go", "package a"),
            ("b/go.mod", PARENT_REPLACE),
            ("b/b.go", "package b"),
        ],
        folders: &[(".", Set::Replace(true))],
        open: BOTH_OPEN,
        want: &[(ViewType::GoMod, ".", &[]), (ViewType::GoMod, "b", &[])],
    },
    Case {
        name: "go.mod with multiple replace",
        files: &[
            ("go.mod", TWO_REPLACED),
            ("a.go", "package a"),
            ("b/go.mod", "module golang.org/b\ngo 1.18"),
            ("b/b.go", "package b"),
            ("c/go.mod", "module golang.org/c\ngo 1.18"),
            ("c/c.go", "package c"),
            ("d/go.mod", "module golang.org/d\ngo 1.18"),
            ("d/d.go", "package d"),
        ],
        folders: &[(".", Set::Replace(true))],
        open: &["b/b.go", "c/c.go", "d/d.go"],
        want: &[(ViewType::GoMod, ".", &[]), (ViewType::GoMod, "d", &[])],
    },
    Case {
        name: "go.mod with replace outside the workspace",
        files: &[
            ("go.mod", "module golang.org/a\ngo 1.18"),
            ("a.go", "package a"),
            ("b/go.mod", PARENT_REPLACE),
            ("b/b.go", "package b"),
        ],
        folders: &[("b", Set::Nothing)],
        open: &["a.go", "b/b.go"],
        want: &[(ViewType::GoMod, "b", &[])],
    },
    Case {
        name: "go.mod with replace directive; workspace replace off",
        files: &[
            ("go.mod", NESTED_REPLACE),
            ("a.go", "package a"),
            ("b/go.mod", MOD_B),
            ("b/b.go", "package b"),
        ],
        folders: &[(".", Set::Replace(false))],
        open: BOTH_OPEN,
        want: &[(ViewType::GoMod, ".", &[]), (ViewType::GoMod, "b", &[])],
    },
];

/// The URI of `name` in the tree.
fn in_tree(name: &str) -> String {
    uri_from_path(&format!("/w/{name}"))
}

/// The folder `dir` of the tree with what upstream sets for it.
fn folder(dir: &str, set: Set) -> Folder {
    let mut settings = Settings::default();
    let mut env = GoEnv {
        goos: "linux".to_owned(),
        goarch: "amd64".to_owned(),
        gopath: "/home/gopher/go".to_owned(),
        ..GoEnv::default()
    };
    match set {
        Set::Nothing => {}
        Set::Replace(on) => {
            let value = [("includeReplaceInWorkspace", on.into())].into();
            assert_eq!(settings.set(&value), None);
        }
        Set::GopathIsTheTree => "/w".clone_into(&mut env.gopath),
        Set::GoworkIsNested => "/w/nested/go.work".clone_into(&mut env.gowork),
    }
    Folder {
        dir: in_tree(dir),
        settings,
        env,
    }
}

#[test]
fn the_zero_config_algorithm() {
    let build = Build::of(("linux", "amd64"), |_| None);
    for case in CASES {
        let memory = Memory::under_w(case.files);
        let folders: Vec<Folder> = case
            .folders
            .iter()
            .map(|&(dir, set)| folder(dir, set))
            .collect();
        let workspace = Workspace {
            source: &memory,
            build: &build,
            folders: &folders.iter().collect::<Vec<&Folder>>(),
        };
        let open: Vec<String> = case.open.iter().map(|name| in_tree(name)).collect();
        let open: Vec<&str> = open.iter().map(String::as_str).collect();
        let views = workspace.select(&open);
        let got: Vec<Seen> = views
            .iter()
            .map(|view| (view.kind, view.root.clone(), view.env_overlay()))
            .collect();
        let want: Vec<Seen> = case
            .want
            .iter()
            .map(|&(kind, root, env)| {
                (
                    kind,
                    in_tree(root),
                    env.iter().map(|&add| add.to_owned()).collect(),
                )
            })
            .collect();
        assert_eq!(got, want, "{}", case.name);
    }
}
