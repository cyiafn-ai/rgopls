//! Times a load of packages against a `go` command that prints a list
//! held in a file, and prints one line per case in the form of the
//! `stopwatch` crate.
//!
//! `load/0` lists nothing: what the three starts of the command cost.
//! `load/200` lists 200 packages of one module, each with five files
//! and up to eight imports. The work of a case is the number of its
//! packages.
//!
//! `graph/200` is what gopls makes of those packages: the packages of
//! its graph and a graph of them. `regraph/200` is that graph again
//! when its last package comes anew, as after a change to its imports.
//! `workspace/200` is the choice of the workspace packages of that
//! graph in a view of the module of the packages, with three files
//! open, two of them of the packages.
//!
//! `record.sh bench` in `tools/gofixtures` times `packages.Load` of
//! go/packages, as gopls calls it, against the same command, and the
//! graph and the workspace packages of gopls for the same packages.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::time::SystemTime;

use rgopls::filters::Folder;
use rgopls::gocommand::Surroundings;
use rgopls::kind::Kind;
use rgopls::load::{Loaded, Request, list};
use rgopls::metadata::{Bounds, Graph, Package, Scope, build, workspace_packages};
use rgopls::views::Source;

/// A session with no file, on disk or open.
struct Nothing;

impl Source for Nothing {
    fn read(&self, uri: &str) -> Result<Cow<'_, [u8]>, String> {
        Err(format!("stat {uri}: no such file or directory"))
    }

    fn language(&self, _uri: &str) -> Option<Kind> {
        None
    }
}

/// What `go list` prints for `count` packages of one module: package
/// `index` has five files and imports the eight packages before it.
fn listing(count: usize) -> String {
    const FILES: &str = r#""f0.go","f1.go","f2.go","f3.go","f4.go""#;
    const MODULE: &str =
        r#"{"Path":"m","Main":true,"Dir":"/w","GoMod":"/w/go.mod","GoVersion":"1.27"}"#;
    let package = |index: usize| {
        let before = index.saturating_sub(8)..index;
        let imports: Vec<String> = before.map(|to| format!("\"m/p{to}\"")).collect();
        format!(
            "{{\"ImportPath\":\"m/p{index}\",\"Dir\":\"/w/p{index}\",\"Name\":\"p{index}\",\
             \"GoFiles\":[{FILES}],\"CompiledGoFiles\":[{FILES}],\"Imports\":[{}],\
             \"Module\":{MODULE}}}\n",
            imports.join(",")
        )
    };
    let packages: Vec<String> = (0..count).map(package).collect();
    packages.concat()
}

/// Times the graph of the packages of `loaded`.
fn graphs(loaded: &Loaded) -> io::Result<()> {
    let rules: [&str; 0] = [];
    let filter = Folder::new("/w", "/cache/mod", &rules);
    let scope = Scope {
        dir: "/tmp",
        standalone: false,
        modules: &[],
        filter: &filter,
    };
    let found = || {
        build(loaded, &scope)
            .outcome
            .map_or_else(|_| Vec::new(), |found| found.packages)
    };
    let count = loaded.packages.len();
    let graph = || Graph::default().with(found());
    stopwatch::report(&format!("graph/{count}"), || graph().packages().len())?;
    let whole = graph();
    let last: Vec<Package> = found().pop().into_iter().collect();
    let again = || whole.with(last.clone()).packages().len();
    stopwatch::report(&format!("regraph/{count}"), again)?;
    let modules = BTreeSet::from(["file:///w/go.mod".to_owned()]);
    let bounds = Bounds {
        source: &Nothing,
        filter: &filter,
        by_modules: true,
        expand: true,
        modules: &modules,
        open: &["file:///w/p1/f0.go", "file:///w/p7/f1.go", "file:///x/y.go"],
    };
    let chosen = || workspace_packages(&whole, &bounds).len();
    stopwatch::report(&format!("workspace/{count}"), chosen)
}

fn main() -> io::Result<()> {
    let home = recorded::scratch("loadbench")?;
    let host = Surroundings::new([("PATH".into(), home.clone().into_os_string())]);
    for count in [0, 200] {
        let file = home.join(format!("listing{count}"));
        fs::write(&file, listing(count))?;
        let script = format!(
            "#!/bin/sh\ncase \"$*\" in\n*ReleaseTags*) echo '[go1.1 go1.27]' ;;\n\
             *GOARCH*) echo 'amd64 gc' ;;\n*) exec /bin/cat {} ;;\nesac\n",
            file.display()
        );
        recorded::program(&home.join("go"), &script)?;
        let request = Request {
            host: &host,
            dir: "/tmp",
            env: &[],
            build_flags: &[],
            query: &["./...".to_owned()],
            unsaved: &[],
            tell: None,
            now: SystemTime::now,
            native: None,
        };
        let load = || list(&request).map_or(0, |loaded| loaded.packages.len());
        stopwatch::report(&format!("load/{count}"), load)?;
        if let Some(loaded) = list(&request).ok().filter(|_| count > 0) {
            graphs(&loaded)?;
        }
    }
    fs::remove_dir_all(home)
}
