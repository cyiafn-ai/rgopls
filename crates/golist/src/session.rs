//! What every step of a listing shares: the request, the main modules
//! and the directories read so far.

use std::collections::HashMap;
use std::rc::Rc;

use gobuild::{Flavour, Package, Scanned};
use gopath::{is_abs, join};

use super::files::{Files, Kind};
use super::gomod::Module;
use super::gopathmode::{check_entries, sources};
use super::mains::{Mains, find, warning_unread};
use super::modules::Modules;
use super::named::{Asked, asked};
use super::needs::{NeedsGo, Step};
use super::paths::{has_path_prefix, in_dir, parent, relative, trim_path_prefix};
use super::request::Request;
use super::tree::Tree;

/// The state of one listing.
#[derive(Debug)]
pub struct Session<'a, F> {
    /// What was asked.
    pub request: &'a Request<'a>,
    /// The directories read so far.
    pub tree: Tree<'a, F>,
    /// What the command line asks for.
    pub asked: Asked,
    /// The main modules, none for a listing without modules.
    pub mains: Mains,
    /// The modules that the main modules require.
    pub modules: Modules,
    /// `GOROOT/src`.
    pub goroot_src: String,
    /// The `src` directories that a listing without modules looks for
    /// packages in: the one of GOROOT, then those of GOPATH. With
    /// modules it is the one of GOROOT alone. They are shared, so a
    /// step can read directories while it goes over them, and no
    /// lookup copies them.
    pub sources: Rc<[String]>,
    /// What the `go` command writes to its standard error as it looks
    /// for packages.
    pub warnings: String,
    /// How many packages of the vendor directory it passed over.
    pub unlisted: usize,
    /// The error of each package that a listing without modules found
    /// nowhere, as the first importer got it.
    pub missed: HashMap<Box<str>, Box<str>>,
}

/// A directory of a module.
#[derive(Clone, Debug)]
pub struct InModule {
    /// Its path.
    pub dir: String,
    /// Whether it has Go files.
    pub has_go: bool,
}

impl<'a, F: Files> Session<'a, F> {
    /// Starts a listing: finds the main module of the request.
    pub(crate) fn new(files: &'a F, request: &'a Request<'a>) -> Step<Self> {
        check_entries(request)?;
        let mut tree = Tree::new(files, request.module_cache);
        let asked = asked(&mut tree, request)?;
        let mut mains = match &asked {
            // The `go` command answers before it reads a module.
            Asked::NotGo(_) => Mains {
                warnings: warning_unread(&mut tree, request)?,
                ..Mains::default()
            },
            Asked::Patterns | Asked::Files(_) => find(&mut tree, request)?,
        };
        let sources = if mains.is_empty() {
            tree.read_comments();
            sources(request)?
        } else {
            vec![request.goroot_src()]
        };
        let warnings = std::mem::take(&mut mains.warnings);
        Ok(Self {
            request,
            tree,
            asked,
            modules: Modules::new(&mains),
            mains,
            goroot_src: request.goroot_src(),
            sources: sources.into(),
            warnings,
            unlisted: 0,
            missed: HashMap::new(),
        })
    }

    /// The main module of a listing without a `go.work` file. Only
    /// the steps that the `go` command leaves out in a workspace ask
    /// for it.
    pub(crate) fn main(&self) -> Step<&Module> {
        self.mains.single().ok_or(NeedsGo::Internal)
    }

    /// Go's `base.ShortPath`: `path` as seen from the working directory
    /// where that is shorter.
    pub(crate) fn short_path(&mut self, path: &str) -> Step<String> {
        if !is_abs(path) || path.contains('\0') {
            return Ok(path.into());
        }
        let short = relative(self.request.dir, &gopath::clean(path));
        // Go takes the shorter path only if it names the same file, and
        // two paths that are both under a file are not known to.
        if short.len() >= path.len() || self.tree.is_under_file(path)? {
            return Ok(path.into());
        }
        Ok(short)
    }

    /// The directory of the package `path` in the main module at
    /// `place` and whether it has Go files, or `None` for a path that is
    /// not in the module or is in a module nested in it.
    pub(crate) fn dir_in_main(&mut self, place: usize, path: &str) -> Step<Option<InModule>> {
        let main = self.mains.modules.get(place).ok_or(NeedsGo::Internal)?;
        let (module, root) = (main.path.clone(), main.root.clone());
        self.dir_in(path, &module, &root)
    }

    /// The directory of the package `path` in the module `module`, whose
    /// files are in `root`, and whether it has Go files: Go's
    /// `dirInModule`. There is `None` for a path that is not in the
    /// module or is in a module nested in it. The `go` command looks for
    /// a nested module only in a module that is no copy in the module
    /// cache, but the index it reads such a copy through leaves out
    /// what is under a second `go.mod` file as well.
    pub(crate) fn dir_in(
        &mut self,
        path: &str,
        module: &str,
        root: &str,
    ) -> Step<Option<InModule>> {
        if !has_path_prefix(path, module) {
            return Ok(None);
        }
        let dir = join(root, trim_path_prefix(path, module));
        let mut at = dir.as_str();
        while at.len() > root.len() {
            if self.tree.is_file(&join(at, "go.mod"))? {
                return Ok(None);
            }
            at = parent(at);
        }
        let has_go = self.has_go(&dir)?;
        Ok(Some(InModule { dir, has_go }))
    }

    /// Whether the directory `dir` is there and has Go files.
    pub(crate) fn has_go(&mut self, dir: &str) -> Step<bool> {
        let id = self.tree.open(dir)?;
        Ok(id
            .and_then(|id| self.tree.dir(id))
            .is_some_and(super::tree::Dir::has_go))
    }

    /// The directory of the package `path` of the standard library, or
    /// `None` where it has none: Go's `findStandardImportPath`.
    pub(crate) fn standard_dir(&mut self, path: &str) -> Step<Option<String>> {
        if !super::paths::is_standard_import_path(path) {
            return Ok(None);
        }
        let dir = join(&self.goroot_src, path);
        let Some(id) = self.tree.open(&dir)? else {
            return Ok(None);
        };
        let is_package = self.tree.dir(id).is_some_and(|dir| match dir.flavour() {
            Flavour::Index => dir.has_go_source(),
            // Without the index Go takes any entry that is named as a
            // Go file, a directory too.
            Flavour::Build => dir.entries.iter().any(|entry| entry.name.ends_with(".go")),
        });
        Ok(is_package.then_some(dir))
    }

    /// Whether `dir` is in the standard library.
    pub(crate) fn is_in_goroot(&self, dir: &str) -> bool {
        in_dir(dir, &self.goroot_src).is_some_and(|rest| !rest.contains('@'))
    }

    /// What the directory `dir` holds as a package for the reader
    /// `flavour`, or `None` where there is no such directory: Go's
    /// `ImportDir`. A listing without modules has one reader.
    pub(crate) fn import(&mut self, dir: &str, flavour: Option<Flavour>) -> Step<Option<Package>> {
        let context = self.request.context;
        let has_modules = !self.mains.is_empty();
        // Where the `go` command builds from the vendor directory it
        // reads every package outside GOROOT with `go/build`.
        let is_vendored = self.mains.vendor.used().is_some() && !self.is_in_goroot(dir);
        let Some(scanned) = self.tree.scan(dir)? else {
            return Ok(None);
        };
        if !has_modules {
            // Without modules the `go` command reads every directory
            // with `go/build`, and asks for the import comments.
            let files = &scanned.scanned;
            return Ok(Some(Package::import_outside_modules(context, dir, files)));
        }
        let flavour = match flavour {
            Some(flavour) => flavour,
            None if is_vendored => Flavour::Build,
            None => scanned.flavour(),
        };
        Ok(Some(Package::import(
            context,
            flavour,
            dir,
            &scanned.scanned,
        )))
    }

    /// What the directory `dir` holds for a walk over directories, or
    /// `None` where there is no such directory: Go's `ImportDir` as
    /// `MatchDirs` and `MatchPackages` call it, read by `go/build`
    /// without import comments, with modules and without. A walk asks
    /// only whether a directory has Go files, so a comment that would
    /// make its one file invalid does not keep the directory.
    pub(crate) fn import_walked(&mut self, dir: &str) -> Step<Option<Package>> {
        let context = self.request.context;
        let Some(scanned) = self.tree.scan(dir)? else {
            return Ok(None);
        };
        let files = &scanned.scanned;
        Ok(Some(Package::import(context, Flavour::Build, dir, files)))
    }

    /// What the Go files of the command line hold as a package, or
    /// `None` where their directory is gone: Go's `ImportDir` over a
    /// directory that shows only those files, in the order of the
    /// command line. A name that is no source file of a package is not
    /// shown.
    pub(crate) fn import_named(&mut self) -> Step<Option<Package>> {
        let Asked::Files(named) = &self.asked else {
            return Err(NeedsGo::Internal);
        };
        let Some(scanned) = self.tree.scan(&named.dir)? else {
            return Ok(None);
        };
        let shown = |name: &str| scanned.scanned.iter().find(|file| *file.name == *name);
        let files: Vec<&Scanned> = named.names.iter().filter_map(|name| shown(name)).collect();
        let context = self.request.context;
        Ok(Some(Package::import_named(context, &named.dir, &files)))
    }

    /// Whether something is at `path`.
    pub(crate) fn exists(&mut self, path: &str) -> Step<bool> {
        Ok(matches!(
            self.tree.kind(path)?,
            Some(Kind::File | Kind::Dir)
        ))
    }
}
