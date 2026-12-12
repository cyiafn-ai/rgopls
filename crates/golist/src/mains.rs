//! The main modules of a listing: the module above the working
//! directory, or the modules that a `go.work` file names. Go's
//! `modload.Init` and what `loadModFile` makes of it.

use std::collections::HashSet;

use gopath::join;

use super::files::Files;
use super::gomod::{Module, above, read, unplaced};
use super::modcache::Release;
use super::needs::{NeedsGo, Step};
use super::paths::in_dir;
use super::replace::Replacements;
use super::request::{ModuleMode, Request};
use super::requires::{direct_paths, drop_excluded, written_requires};
use super::tree::Tree;
use super::vendor::Vendor;
use super::work;

/// The main modules of a listing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mains {
    /// The modules: one, or those of a `go.work` file in its order. A
    /// listing without modules has none.
    pub modules: Vec<Module>,
    /// The directory of the `go.work` file, or `None` without one.
    pub work_dir: Option<Box<str>>,
    /// The directories that `replace` lines of the modules put in the
    /// place of modules.
    pub replacements: Replacements,
    /// What the vendor directory beside `go.mod` or `go.work` is to
    /// the `go` command.
    pub vendor: Vendor,
    /// The place of the module whose directory is the nearest one with
    /// a `go.mod` file at or above the working directory: Go's
    /// `modContainingCWD`.
    pub at_cwd: Option<usize>,
    /// Whether the `go.mod` file of a module that is alone requires a
    /// version that it excludes, or has a `toolchain` line that the
    /// `go` command takes out. It passes over the line, and when the
    /// packages are loaded it wants the file changed. It asks no such
    /// thing of a workspace.
    pub needs_change: bool,
    /// What the `go` command warns of as it reads the main modules.
    pub warnings: String,
    /// The paths that the main modules require directly: for a module
    /// that is alone the lines it does not exclude, and for a workspace
    /// every line (Go's `rootsFromModFile` and `directRequirements`).
    pub direct: HashSet<Box<str>>,
}

impl Mains {
    /// Whether the listing is one without modules.
    pub(crate) const fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// Whether the modules are those of a `go.work` file.
    pub(crate) const fn is_workspace(&self) -> bool {
        self.work_dir.is_some()
    }

    /// Whether an `exclude` line of a main module names `release`. The
    /// `go` command then passes over every requirement of it.
    pub(crate) fn excludes(&self, release: &Release) -> bool {
        let mut modules = self.modules.iter();
        modules.any(|module| module.excludes.contains(release))
    }

    /// The main module of a listing without a `go.work` file.
    pub(crate) const fn single(&self) -> Option<&Module> {
        match self.modules.as_slice() {
            [module] if !self.is_workspace() => Some(module),
            _ => None,
        }
    }

    /// Whether the main module is alone and written for a Go older
    /// than 1.17. The `go` command then reads the graph of all
    /// `go.mod` files before it looks for a package.
    pub(crate) fn is_unpruned(&self) -> bool {
        self.single().is_some_and(|module| !module.is_pruned())
    }

    /// The place of the module with the path `path`.
    pub(crate) fn of_path(&self, path: &str) -> Option<usize> {
        self.modules.iter().position(|module| &*module.path == path)
    }

    /// The place of the module whose directory is `root`.
    pub(crate) fn of_root(&self, root: &str) -> Option<usize> {
        self.modules.iter().position(|module| &*module.root == root)
    }

    /// Go's `DirImportPath`: the import path of the directory `dir` in
    /// the main modules, or `.` where none has it. The module whose
    /// directory it is comes first, then of the modules above it the
    /// one with the greatest path.
    pub(crate) fn dir_import_path(&self, dir: &str) -> String {
        if let Some(module) = self.modules.iter().find(|module| *module.root == *dir) {
            return module.path.to_string();
        }
        let above = self.modules.iter().filter_map(|module| {
            let rest = in_dir(dir, &module.root)?;
            Some((&module.path, rest))
        });
        let Some((path, rest)) = above.max_by_key(|(path, _)| *path) else {
            return ".".into();
        };
        let vendored = rest.strip_prefix("vendor/");
        vendored.map_or_else(|| join(path, rest), String::from)
    }

    /// The vendor directory: beside `go.work`, or in the main module
    /// that is alone.
    pub(crate) fn vendor_dir(&self) -> Step<String> {
        let root = match (&self.work_dir, self.modules.as_slice()) {
            (Some(dir), _) => &**dir,
            (None, [module]) => &*module.root,
            (None, _) => return Err(NeedsGo::Internal),
        };
        Ok(join(root, "vendor"))
    }

    /// Go's words for where a directory has to be.
    pub(crate) const fn scope(&self) -> &'static str {
        if self.is_workspace() {
            "modules listed in go.work or their selected dependencies"
        } else {
            "main module or its selected dependencies"
        }
    }
}

/// Where the `go` command passes over a `go.mod` file: the directory
/// for temporary files, as far as it is known here. The command asks
/// TMPDIR, which a request does not have.
const TEMP_DIR: &str = "/tmp";

/// The warning of the `go` command for a `go.mod` file in the first
/// entry of GOPATH: the end of Go's `modload.Init`. It says so once it
/// works with modules, and goes on with them all the same.
fn gopath_warning<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>) -> Step<String> {
    let Some(first) = request.gopath.first().filter(|entry| !entry.is_empty()) else {
        return Ok(String::new());
    };
    let found = tree.kind(&join(first, "go.mod"))?;
    Ok(found.map_or_else(String::new, |_| {
        format!("go: warning: ignoring go.mod in $GOPATH {first}\n")
    }))
}

/// How the `go` command starts: the choice of Go's `modload.Init`,
/// which reads no module yet.
enum Init {
    /// Without modules.
    Without,
    /// With modules and none to read: GO111MODULE is `on`, and no
    /// directory at or above the working directory has a `go.mod` file.
    Nowhere,
    /// With the modules of the `go.work` file `file`. `nearest` is the
    /// nearest directory with a `go.mod` file at or above the working
    /// directory.
    Workspace {
        file: String,
        nearest: Option<Box<str>>,
    },
    /// With the module of this directory.
    Alone(Box<str>),
}

/// Finds how the `go` command starts for a request.
fn init<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>) -> Step<Init> {
    if request.modules == ModuleMode::Off {
        return Ok(Init::Without);
    }
    let nearest = above(tree, request.dir, "go.mod", "")?;
    if let Some(file) = work::find_file(tree, request)? {
        return Ok(Init::Workspace { file, nearest });
    }
    match nearest {
        None if request.modules == ModuleMode::Auto => Ok(Init::Without),
        None => Ok(Init::Nowhere),
        Some(root) if *root == *TEMP_DIR => Err(NeedsGo::NoModule),
        Some(root) => Ok(Init::Alone(root)),
    }
}

/// What the `go` command warns of as it starts where it then answers
/// without reading a module: for Go files of the command line with an
/// argument that is none.
pub fn warning_unread<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>) -> Step<String> {
    match init(tree, request)? {
        Init::Without => Ok(String::new()),
        Init::Nowhere | Init::Workspace { .. } | Init::Alone(_) => gopath_warning(tree, request),
    }
}

/// Finds and reads the main modules of a request, as the `go` command
/// does when it starts. There are none where the command works without
/// modules.
pub fn find<F: Files>(tree: &mut Tree<'_, F>, request: &Request<'_>) -> Step<Mains> {
    let root = match init(tree, request)? {
        Init::Without => return Ok(Mains::default()),
        Init::Nowhere => return Err(NeedsGo::NoModule),
        Init::Workspace { file, nearest } => {
            let work = work::read(tree, request, &file)?;
            let modules = work.modules;
            return Ok(Mains {
                at_cwd: nearest
                    .and_then(|root| modules.iter().position(|module| module.root == root)),
                modules,
                work_dir: Some(work.dir),
                replacements: work.replacements,
                vendor: work.vendor,
                needs_change: false,
                warnings: [gopath_warning(tree, request)?, work.warnings].concat(),
                direct: work.direct,
            });
        }
        Init::Alone(root) => root,
    };
    if in_dir(&root, request.toolchain.goroot).is_some() {
        return Err(NeedsGo::InGoroot);
    }
    if in_dir(&root, request.module_cache).is_some() {
        // The `go` command has rules of its own for a module that was
        // downloaded, and gopls opens its files from the module that
        // requires it.
        return Err(NeedsGo::InModuleCache);
    }
    let alone = read(tree, request, &root)?;
    let mut modules = vec![alone.module];
    let written = written_requires(&modules);
    let needs_change = drop_excluded(&mut modules) || alone.drops_toolchain;
    let replacements = Replacements::new(&modules, None, &[])?;
    unplaced(&modules, &replacements).map_or(Ok(()), Err)?;
    let vendor = alone.vendor.settled(&modules, &written, &replacements)?;
    let needs_change =
        needs_change || vendor.used().is_some() && modules.iter().any(Module::drops_indirect);
    let direct = direct_paths(&modules);
    Ok(Mains {
        replacements,
        modules,
        work_dir: None,
        vendor,
        at_cwd: Some(0),
        needs_change,
        warnings: gopath_warning(tree, request)?,
        direct,
    })
}
