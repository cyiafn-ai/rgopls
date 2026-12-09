//! Times the choice of views for three workspaces held in memory, and
//! prints one line per case in the form of the `stopwatch` crate.
//!
//! `views/work` has two `go.work` files and three modules, with a file
//! of each module open. `views/module50` has one module and fifty open
//! files with a build constraint, ten directories deep in threes.
//! `views/ports` has four open files, two of them for other systems and
//! one for none. The work of a case is the number of its views.
//!
//! `record.sh bench` in `tools/gofixtures` times gopls's own choice on
//! the same cases and prints the same lines.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io;

use rgopls::kind::Kind;
use rgopls::settings::Settings;
use rgopls::views::{Build, Folder, GoEnv, Source, Workspace};

/// Files under `/w`, some of them open as Go files with the text they
/// have on disk. Like the files of the Go program, they are found by
/// the cleaned path of a URI, so that the two programs pay the same
/// for a read.
#[derive(Default)]
struct Tree {
    /// The text of each file, by its path.
    files: HashMap<String, Vec<u8>>,
    /// The URIs of the open files.
    open: Vec<String>,
}

impl Tree {
    /// The tree with `files`, each a name under `/w` and a text, and
    /// the files named in `open` open.
    fn new(files: &[(String, &str)], open: &[String]) -> Self {
        let at = |(name, text): &(String, &str)| (format!("/w/{name}"), text.as_bytes().to_vec());
        Self {
            files: files.iter().map(at).collect(),
            open: open
                .iter()
                .map(|name| format!("file:///w/{name}"))
                .collect(),
        }
    }

    /// Times the choice of the views of this tree as the case `name`.
    fn time(&self, name: &str) -> io::Result<()> {
        let folders = [Folder {
            dir: "file:///w".to_owned(),
            settings: Settings::default(),
            env: GoEnv {
                goos: "linux".to_owned(),
                goarch: "amd64".to_owned(),
                gopath: "/gp".to_owned(),
                ..GoEnv::default()
            },
        }];
        let build = Build::of(("linux", "amd64"), |_| None);
        let workspace = Workspace {
            source: self,
            build: &build,
            folders: &folders.iter().collect::<Vec<&Folder>>(),
        };
        let open: Vec<&str> = self.open.iter().map(String::as_str).collect();
        stopwatch::report(name, || workspace.select(&open).len())
    }
}

impl Source for Tree {
    fn read(&self, uri: &str) -> Result<Cow<'_, [u8]>, String> {
        let path = gopath::clean(&protocol::path_of(uri).unwrap_or_default());
        let text = self.files.get(&path);
        text.map(|text| Cow::Borrowed(&**text))
            .ok_or_else(|| format!("stat {path}: no such file or directory"))
    }

    fn language(&self, uri: &str) -> Option<Kind> {
        self.open.iter().any(|open| open == uri).then_some(Kind::Go)
    }
}

/// A file name as an owned string, beside its text.
fn file<'a>(name: &str, text: &'a str) -> (String, &'a str) {
    (name.to_owned(), text)
}

fn main() -> io::Result<()> {
    const MOD_A: &str = "module golang.org/a\ngo 1.18\n";
    const BUILT: &str = "// Copyright\n\n//go:build linux || darwin\n\npackage sub\n\nimport \"fmt\"\n\nfunc F() { fmt.Println() }\n";
    let names =
        |names: &[&str]| -> Vec<String> { names.iter().map(|&name| name.to_owned()).collect() };
    let work = [
        file("go.work", "go 1.18\nuse (\n\t./a\n\t./b\n)\n"),
        file("a/go.mod", MOD_A),
        file("a/a.go", "package a"),
        file("b/go.work", "go 1.18\nuse (\n\t.\n)\n"),
        file("b/go.mod", "module golang.org/b\ngo 1.18\n"),
        file("b/b.go", "package b"),
        file("b/c/go.mod", "module golang.org/c\ngo 1.18\n"),
        file("b/c/c.go", "package c"),
    ];
    Tree::new(&work, &names(&["a/a.go", "b/b.go", "b/c/c.go"])).time("views/work")?;
    let fifty: Vec<String> = (0..50)
        .map(|index| format!("internal/pkg{}/sub/file{index}.go", index % 10))
        .collect();
    let mut module = vec![file("go.mod", MOD_A)];
    module.extend(fifty.iter().map(|name| (name.clone(), BUILT)));
    Tree::new(&module, &fifty).time("views/module50")?;
    let ports = [
        file("go.mod", MOD_A),
        file("a.go", "package a\n"),
        file("w.go", "//go:build windows\n\npackage a\n"),
        file("p.go", "//go:build plan9 && arm\n\npackage a\n"),
        file("n.go", "//go:build ignore\n\npackage a\n"),
    ];
    Tree::new(&ports, &names(&["a.go", "w.go", "p.go", "n.go"])).time("views/ports")
}
