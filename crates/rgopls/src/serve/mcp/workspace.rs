//! The tool `go_workspace`: gopls's `internal/mcp/workspace.go`.

use std::borrow::Cow;
use std::io::Write;

use gomodfile::File;
use json::Value;

use crate::serve::server::Server;
use crate::serve::view::View;
use crate::views::{ViewType, in_dir};

/// What the tool says of a single view of no module with no package.
const NOT_GO: &str =
    "This is not a Go workspace. To work on Go code, open a directory inside a Go module.";

/// What each view of the session builds and from which modules, or of
/// the views about the argument `dir` if there are any: those that hold
/// it or that it holds.
pub fn summary<W: Write + Send>(server: &Server<W>, arguments: &Value<'_>) -> String {
    let mut views: Vec<&View> = server.views.iter().collect();
    let dir = arguments
        .get("dir")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !dir.is_empty() {
        let target = dir_path(dir);
        let about = |view: &&View| {
            let root = root_of(view);
            in_dir(&root, &target) || in_dir(&target, &root)
        };
        let matched: Vec<&View> = views.iter().copied().filter(about).collect();
        if !matched.is_empty() {
            views = matched;
        }
    }
    let mut out = String::new();
    let alone = views.len() == 1;
    for view in views {
        let kind = view.definition.kind;
        let unsure = matches!(kind, ViewType::AdHoc | ViewType::GoPackagesDriver);
        if alone && unsure && view.packages.workspace.is_empty() {
            return NOT_GO.to_owned();
        }
        summarize(server, view, &mut out);
        out.push('\n');
    }
    out
}

/// Appends what `view` builds and from which modules.
fn summarize<W: Write + Send>(server: &Server<W>, view: &View, out: &mut String) {
    let dir = root_of(view);
    let line = match view.definition.kind {
        ViewType::GoPackagesDriver => format!(
            "The `{dir}` directory is loaded using a custom golang.org/x/tools/go/packages driver.\nThis indicates a non-standard build system.\n"
        ),
        ViewType::Gopath => {
            format!("The `{dir}` directory is loaded using a the legacy GOPATH build system.\n")
        }
        ViewType::GoMod => {
            format!("The `{dir}` directory uses Go modules, with the following main modules:\n")
        }
        ViewType::GoWork => {
            let gowork = protocol::path_of(&view.definition.gowork).unwrap_or_default();
            format!(
                "The `{dir}` directory is in the go workspace defined by `{gowork}`, with the following main modules:\n"
            )
        }
        ViewType::AdHoc => {
            format!("The `{dir}` directory is an ad-hoc Go package, not in a Go module.\n")
        }
    };
    out.push_str(&line);
    if matches!(view.definition.kind, ViewType::GoMod | ViewType::GoWork) {
        modules(server, view, out);
    }
}

/// Appends a line for each `go.mod` file of the modules `view` works
/// on, with the path of its module where the file says it.
fn modules<W: Write + Send>(server: &Server<W>, view: &View, out: &mut String) {
    for uri in view.mod_files() {
        let path = protocol::path_of(uri).unwrap_or_default();
        out.push('\t');
        out.push_str(&path);
        if let Some(module) = module_path(server, uri, &path) {
            out.push_str(" (module ");
            out.push_str(&module);
            out.push(')');
        }
        out.push('\n');
    }
}

/// The module path that the `go.mod` file `uri` at `path` declares, as
/// the session reads it.
fn module_path<W: Write + Send>(server: &Server<W>, uri: &str, path: &str) -> Option<String> {
    let content = server.session.text(uri).ok()?;
    let file = File::parse(path, &content).ok()?;
    let module = file.module?;
    Some(String::from_utf8_lossy(file.syntax.text(module.value)).into_owned())
}

/// The directory of `view`.
fn root_of(view: &View) -> String {
    let root = protocol::path_of(&view.definition.root).unwrap_or_default();
    root.into_owned()
}

/// The path of the directory that the argument `dir` names, a path or
/// a `file://` URI: gopls's `parseDirURI`.
fn dir_path(dir: &str) -> String {
    let parsed = dir
        .starts_with("file://")
        .then(|| protocol::parse_document_uri(dir).ok())
        .flatten();
    let uri = parsed.map_or_else(|| protocol::uri_from_path(dir), Cow::into_owned);
    let path = protocol::path_of(&uri).unwrap_or_default();
    path.into_owned()
}
