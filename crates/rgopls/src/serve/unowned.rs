//! What gopls says of an open Go file that no package of a view has,
//! in a view whose load went well: the second half of its
//! `Snapshot.orphanedFileDiagnostics`. The file is in a module the
//! view does not work on, or the `go` command left it out, or gopls
//! does not know why it has no package.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::constrained;
use super::server::Server;
use super::view::View;
use crate::metadata::Uri;
use crate::views::{find_root, in_dir};

/// What is said of a file, and the fixes that go with it as JSON, or
/// nothing where there are none.
pub type Said = (String, String);

/// What the packages of a view tell of the files they do not have.
#[derive(Debug, Default)]
pub struct Listed<'a> {
    /// The URIs of the `go.mod` files of the modules of all packages.
    gomods: BTreeSet<String>,
    /// The URIs of the files the `go` command left out of a package.
    ignored: BTreeSet<&'a str>,
}

impl<'a> Listed<'a> {
    /// What the packages of `view` tell.
    pub fn of(view: &'a View) -> Self {
        let mut listed = Self::default();
        let mut last = None;
        for package in view.packages.graph.packages() {
            // The packages of a module share it, and stand together.
            let module = package.module.as_ref();
            let again = match (module, last) {
                (Some(module), Some(last)) => Arc::ptr_eq(module, last),
                _ => false,
            };
            if let Some(module) = module.filter(|module| !again && !module.go_mod.is_empty()) {
                listed
                    .gomods
                    .insert(protocol::uri_from_path(&module.go_mod));
            }
            last = module;
            let ignored = package.ignored_files.iter();
            listed.ignored.extend(ignored.map(Uri::as_str));
        }
        listed
    }
}

/// What gopls tells the user who has a new enough Go to do about a
/// file in a module the view does not work on, when the module is in
/// the directory `module` as seen from the folder: the words, and the
/// fixes as titles with the commands they run. `all` says whether the
/// module is below the folder, where one command can take in every
/// module.
fn advice(view: &View, module: &str, all: bool) -> (String, Vec<Fix>) {
    let gowork = &view.definition.gowork;
    let init = gowork.is_empty();
    let one = Fix {
        title: if init {
            "Add a go.work file using this module"
        } else {
            "Use this module in your go.work file"
        },
        run: if init {
            "Run `go work init && go work use`"
        } else {
            "Run `go work use`"
        },
        args: vec!["use".to_owned(), module.to_owned()],
    };
    let every = Fix {
        title: if init {
            "Add a go.work file using all modules in your workspace"
        } else {
            "Use all modules in your workspace"
        },
        run: if init {
            "Run `go work init && go work use -r`"
        } else {
            "Run `go work use -r`"
        },
        args: ["use", "-r", "."].map(str::to_owned).to_vec(),
    };
    let words = if init {
        "To fix this problem, you can add a go.work file that uses this directory.".to_owned()
    } else {
        format!("To fix this problem, you can add this module to your go.work file ({gowork})")
    };
    let mut fixes = vec![one];
    fixes.extend(all.then_some(every));
    (words, fixes)
}

/// A fix gopls offers with a diagnostic: a run of `go work`.
struct Fix {
    /// What the editor calls it.
    title: &'static str,
    /// What the command is called.
    run: &'static str,
    /// The arguments of `go work`.
    args: Vec<String>,
}

/// The fixes `fixes` for a diagnostic of `view` as the JSON gopls
/// sends with it: its `lazyFixesJSON` of code actions, each with the
/// command `gopls.run_go_work_command`.
fn bundled(view: &View, fixes: &[Fix]) -> String {
    if fixes.is_empty() {
        return String::new();
    }
    let init = view.definition.gowork.is_empty();
    let mut out = String::from("{\"Actions\":[");
    for (place, fix) in fixes.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        out.push_str("{\"title\":");
        json::write_str(&mut out, fix.title);
        out.push_str(",\"kind\":\"quickfix\",\"command\":{\"title\":");
        json::write_str(&mut out, fix.run);
        out.push_str(",\"command\":\"gopls.run_go_work_command\",\"arguments\":[{\"ViewID\":");
        json::write_str(&mut out, &view.id.to_string());
        out.extend([",\"InitFirst\":", if init { "true" } else { "false" }]);
        out.push_str(",\"Args\":[");
        for (place, arg) in fix.args.iter().enumerate() {
            if place > 0 {
                out.push(',');
            }
            json::write_str(&mut out, arg);
        }
        out.push_str("]}]}}");
    }
    out.push_str("]}");
    out
}

/// What is said of a file in the module of the `go.mod` file `gomod`,
/// a URI, which `view` does not work on: how to take the module into
/// the workspace.
fn outside(view: &View, gomod: &str) -> Said {
    let module = protocol::dir_path(gomod).unwrap_or_default();
    let folder = view.dir();
    let below = in_dir(&folder, &module);
    let module = gopath::rel(&folder, &module).unwrap_or(module);
    let (fix, fixes) = if view.folder.env.go_version >= 18 {
        advice(view, &module, below)
    } else {
        let fix = concat!(
            "To work with multiple modules simultaneously, please upgrade to Go 1.18 or\n",
            "later, reinstall gopls, and use a go.work file.",
        );
        (fix.to_owned(), Vec::new())
    };
    let message = format!(
        concat!(
            "This file is within module {}, which is not included in your workspace.\n{}\n",
            "See the documentation for more information on setting up your workspace:\n",
            "https://github.com/golang/tools/blob/master/gopls/doc/workspace.md.",
        ),
        gosyntax::literal::quote(&module),
        fix,
    );
    (message, bundled(view, &fixes))
}

/// What gopls guesses of a file the `go` command left out of a
/// package: a build constraint in the file, one in its name, or
/// nothing.
fn left_out<W>(server: &Server<W>, uri: &str, path: &str) -> &'static str {
    let open = server.session.overlay(uri);
    if open.is_some_and(|open| constrained::is_constrained(open.text())) {
        return concat!(
            "This file may be excluded due to its build tags; try adding \"-tags=<build tag>\" ",
            "to your gopls \"buildFlags\" configuration\n",
            "See the documentation for more information on working with build tags:\n",
            "https://github.com/golang/tools/blob/master/gopls/doc/settings.md#buildflags.",
        );
    }
    let name = path.rsplit('/').next().unwrap_or_default();
    if name.contains('_') {
        "This file may be excluded due to its GOOS/GOARCH, or other build constraints."
    } else {
        "This file is ignored by your gopls build."
    }
}

/// What is said of the open Go file `uri`, which no package of `view`
/// has. `listed` is what the packages of the view tell.
pub fn said<W>(server: &Server<W>, view: &View, listed: &Listed<'_>, uri: &str) -> Said {
    // The decoder has read the URI as that of a file.
    let path = protocol::path_of(uri).unwrap_or_default();
    let dir = protocol::dir_path(uri).unwrap_or_default();
    let gomod = find_root(&server.session, &protocol::uri_from_path(&dir), "go.mod");
    if !gomod.is_empty() {
        // A module some package was listed of, or one the view works
        // on without a package in it, is no news to the user.
        let known = listed.gomods.contains(&gomod) || view.mod_files().any(|own| own == gomod);
        if !known {
            return outside(view, &gomod);
        }
    }
    let message = if listed.ignored.contains(uri) {
        let why = left_out(server, uri, &path);
        format!("No packages found for open file {path}.\n{why}")
    } else {
        format!("No packages found for open file {path}.")
    };
    (message, String::new())
}
