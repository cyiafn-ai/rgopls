//! The main module: the `go.mod` file above the working directory.

use std::cmp::Ordering;

use gomodfile::File;
use gopath::join;

use super::files::Files;
use super::gover::{compare, from_toolchain};
use super::modpath::check_import_path;
use super::needs::{NeedsGo, Step};
use super::paths::{in_dir, parent, relative};
use super::request::Request;
use super::tree::Tree;

/// The first Go that knows toolchain lines: Go's `GoStrictVersion`.
const FIRST_STRICT_GO: &str = "1.21";

/// The first Go whose modules are built from their vendor directory.
const FIRST_VENDOR_GO: &str = "1.14";

/// The Go version of a module that names none.
const DEFAULT_GO: &str = "1.16";

/// The main module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    /// Its path.
    pub path: Box<str>,
    /// Its directory.
    pub root: Box<str>,
    /// The version of its `go` directive.
    pub go_version: Box<str>,
    /// Why the `go` command does not build from the vendor directory
    /// that the module has, in Go's words, or `None` without one.
    pub build_mod_reason: Option<Box<str>>,
}

impl Module {
    /// The path of its `go.mod` file.
    #[must_use]
    pub fn go_mod(&self) -> String {
        join(&self.root, "go.mod")
    }
}

/// The nearest directory at or above `dir` that has the file `name`.
fn above<F: Files>(
    tree: &mut Tree<'_, F>,
    dir: &str,
    name: &str,
    stop: &str,
) -> Step<Option<Box<str>>> {
    let mut at = dir;
    loop {
        if tree.is_file(&join(at, name))? {
            return Ok(Some(at.into()));
        }
        let up = parent(at);
        if up == at || up == stop {
            return Ok(None);
        }
        at = up;
    }
}

/// The verb of the first directive that the loader does not handle.
fn unhandled(file: &File) -> Option<&'static str> {
    [
        ("require", file.requires.is_empty()),
        ("replace", file.replaces.is_empty()),
        ("exclude", file.excludes.is_empty()),
        ("retract", file.retracts.is_empty()),
        ("tool", file.tools.is_empty()),
        ("ignore", file.ignores.is_empty()),
        ("godebug", file.godebugs.is_empty()),
    ]
    .into_iter()
    .find_map(|(verb, is_absent)| (!is_absent).then_some(verb))
}

/// A text of a `go.mod` file as a string.
fn text(file: &File, text: gomodfile::Text) -> Step<&str> {
    str::from_utf8(file.syntax.text(text)).or(Err(NeedsGo::ModulePath))
}

/// Why the `go` command does not build from the vendor directory of the
/// module in `root`, whose go line says `written`: Go's
/// `BuildModReason`. It is `None` without such a directory, and where
/// the `go` command does build from it the module is left to it.
fn vendor_unused<F: Files>(
    tree: &mut Tree<'_, F>,
    root: &str,
    written: Option<&str>,
) -> Step<Option<Box<str>>> {
    if !tree.is_dir(&join(root, "vendor"))? {
        return Ok(None);
    }
    let version = match written {
        None => "unspecified",
        Some(version) if compare(version, FIRST_VENDOR_GO) == Ordering::Less => version,
        Some(_) => return Err(NeedsGo::Vendor),
    };
    let reason = format!("Go version in go.mod is {version}, so vendor directory was not used.");
    Ok(Some(reason.into()))
}

/// Reads the `go.mod` file of the module in `root`.
fn read<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>, root: &str) -> Step<Module> {
    let name = join(root, "go.mod");
    let data = tree.read(&name)?;
    // The `go` command names the file as seen from where it runs.
    let short = relative(request.dir, &name);
    let shown = if short.len() < name.len() {
        &short
    } else {
        &name
    };
    let file =
        File::parse(shown, &data).map_err(|errors| NeedsGo::GoMod(errors.to_string().into()))?;
    if let Some(verb) = unhandled(&file) {
        return Err(NeedsGo::Directive(verb));
    }
    let local = request.toolchain.version;
    let go_version = file.go.map_or(Ok(DEFAULT_GO), |go| text(&file, go.value))?;
    let toolchain = file
        .toolchain
        .map_or(Ok(""), |entry| text(&file, entry.value))?;
    let is_newer = |version: &str| compare(version, local) == Ordering::Greater;
    if is_newer(go_version) || is_newer(from_toolchain(toolchain)) {
        return Err(NeedsGo::NewerGo);
    }
    // The `go` command takes out a toolchain line that says what the
    // go line says, or names a Go from before there were such lines,
    // and it refuses to work until that is done. With a line for an
    // older Go than the go line it refuses or not, depending on what
    // the packages import, so that is left to it too.
    let named = from_toolchain(toolchain);
    let is_needed = compare(named, go_version) == Ordering::Greater
        && compare(named, FIRST_STRICT_GO) != Ordering::Less;
    if file.toolchain.is_some() && !is_needed {
        return Err(NeedsGo::Untidy);
    }
    let module = file.module.ok_or(NeedsGo::ModulePath)?;
    let path = text(&file, module.value)?;
    if matches!(path, "go" | "toolchain") || check_import_path(path).is_err() {
        return Err(NeedsGo::ModulePath);
    }
    let written = file.go.is_some().then_some(go_version);
    Ok(Module {
        path: path.into(),
        root: root.into(),
        go_version: go_version.into(),
        build_mod_reason: vendor_unused(tree, root, written)?,
    })
}

/// Finds and reads the main module of a request, as the `go` command
/// does when it starts.
pub fn find<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>) -> Step<Module> {
    let goroot = request.toolchain.goroot;
    if above(tree, request.dir, "go.work", goroot)?.is_some() {
        return Err(NeedsGo::Workspace);
    }
    let root = above(tree, request.dir, "go.mod", "")?.ok_or(NeedsGo::NoModule)?;
    if in_dir(&root, goroot).is_some() {
        return Err(NeedsGo::InGoroot);
    }
    read(tree, request, &root)
}
