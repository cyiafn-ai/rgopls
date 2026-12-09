//! Go files named on the command line. The `go` command makes one
//! package of them, whatever package their directory holds: the start
//! of Go's `PackagesAndErrors`, `GoFilesPackage` up to the reading of
//! the files, and `ImportFromFiles` up to the walk.

use gobuild::{Context, Raw};
use gopath::join;

use super::files::Files;
use super::gomod::Module;
use super::gopathmode::sources;
use super::list::Listing;
use super::needs::{NeedsGo, Step};
use super::package::{ErrorId, Package, PackageError};
use super::paths::{base, in_dir};
use super::request::Request;
use super::resolve::{Graph, resolve};
use super::session::Session;
use super::tree::Tree;

/// The import path of the package that the `go` command makes of the
/// Go files of a command line.
pub const COMMAND_LINE: &str = "command-line-arguments";

/// Go files of one directory, named on the command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// Their directory.
    pub dir: Box<str>,
    /// Their names in it, in the order of the command line, each as
    /// often as it is there.
    pub names: Vec<Box<str>>,
}

/// What a command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Packages, by patterns.
    Patterns,
    /// The package of these Go files.
    Files(Named),
    /// Go files and something that is none. It holds the first
    /// argument that does not end in `.go`: the `go` command answers
    /// with one package that has this name and an error.
    NotGo(Box<str>),
}

/// Whether an argument is written as a Go file.
fn is_go_name(written: &str) -> bool {
    written.strip_suffix(".go").is_some()
}

/// What the arguments of `request` ask for. They are Go files when one
/// of them ends in `.go` and names a file. The `go` command then stops
/// over one that names nothing or a directory, and over files of two
/// directories, which are told by how the arguments are written.
pub fn asked<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>) -> Step<Asked> {
    let mut is_named = false;
    for written in request.patterns {
        let is_file = is_go_name(written) && tree.is_file(&request.absolute(written))?;
        is_named = is_named || is_file;
    }
    if !is_named {
        return Ok(Asked::Patterns);
    }
    if let Some(other) = request.patterns.iter().find(|one| !is_go_name(one)) {
        return Ok(Asked::NotGo((*other).into()));
    }
    let mut dir: Option<String> = None;
    let mut names = Vec::with_capacity(request.patterns.len());
    for written in request.patterns {
        let own = gopath::dir(written);
        let is_apart = dir.as_ref().is_some_and(|dir| *dir != own);
        if is_apart || !tree.is_file(&request.absolute(written))? {
            return Err(NeedsGo::FilesStop);
        }
        dir = Some(own);
        names.push(base(written).into());
    }
    let dir = request.absolute(&dir.unwrap_or_default());
    Ok(Asked::Files(Named {
        dir: dir.into(),
        names,
    }))
}

impl Named {
    /// What the module loader takes the files to import, and their
    /// tests after that, each list sorted: Go's `ScanFiles`. Every file
    /// counts whatever build it is for, but one that imports `C` in a
    /// build without cgo. The `go` command stops when no file counts,
    /// and at a NUL byte.
    fn imports<F: Files>(&self, tree: &Tree<'_, F>, context: &Context) -> Step<Vec<Box<str>>> {
        let (mut imports, mut test_imports) = (Vec::new(), Vec::new());
        let mut counted = 0_usize;
        for name in &self.names {
            let source = tree.read(&join(&self.dir, name))?;
            let raw = Raw::read(&source).ok_or(NeedsGo::FilesStop)?;
            if raw.imports_c && !context.loader_tag("cgo") {
                continue;
            }
            counted = counted.saturating_add(1);
            let list = if name.ends_with("_test.go") {
                &mut test_imports
            } else {
                &mut imports
            };
            // A path that is no UTF-8 is no path a package can be asked
            // for. `C` stays, which the walk over a directory drops:
            // the module loader then knows it as a package without a
            // directory, and the tests that import it get that error.
            let paths = raw.paths.iter();
            list.extend(paths.filter_map(|path| str::from_utf8(path).ok().map(Box::from)));
        }
        if counted == 0 {
            return Err(NeedsGo::FilesStop);
        }
        for list in [&mut imports, &mut test_imports] {
            list.sort_unstable();
            list.dedup();
        }
        imports.append(&mut test_imports);
        Ok(imports)
    }

    /// Leaves files in the standard library or in a directory of
    /// GOPATH to the `go` command: there the package has the import
    /// path of its directory while it is loaded.
    fn refuse_place(&self, request: &Request<'_>) -> Step<()> {
        let goroot = [request.goroot_src()];
        let gopath = sources(request)?;
        let mut all = goroot.iter().chain(&gopath);
        if all.any(|source| in_dir(&self.dir, source).is_some()) {
            return Err(NeedsGo::InGopath);
        }
        Ok(())
    }
}

/// The first walk for the Go files of the command line: Go's
/// `ImportFromFiles`, which resolves what the files and their tests
/// import. A listing without modules has no first walk.
pub fn first_walk<F: Files>(session: &mut Session<'_, F>) -> Step<Option<Graph>> {
    let Asked::Files(named) = &session.asked else {
        return Err(NeedsGo::Internal);
    };
    let named = named.clone();
    let graph = if session.mains.is_empty() {
        None
    } else {
        let alone = session.mains.single();
        if alone.is_some_and(Module::requires_two_versions) {
            // The `go` command reads the files once it has the modules.
            return Err(NeedsGo::Stops);
        }
        let roots = named.imports(&session.tree, session.request.context)?;
        Some(resolve(session, &roots, false)?)
    };
    // The `go` command reads the modules before it reads the directory.
    named.refuse_place(session.request)?;
    Ok(graph)
}

/// What the `go` command answers for Go files and an argument `name`
/// that is none: one package with that name, no path and an error.
pub fn not_go(name: &str) -> Listing {
    let package = Package {
        name: name.into(),
        error: Some(ErrorId(0)),
        ..Package::default()
    };
    let error = PackageError {
        err: format!("named files must be .go files: {name}").into(),
        ..PackageError::default()
    };
    Listing {
        packages: vec![package],
        errors: vec![error],
        modules: Vec::new(),
        required: Vec::new(),
        warnings: String::new(),
    }
}
