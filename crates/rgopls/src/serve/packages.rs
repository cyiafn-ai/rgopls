//! The packages a view keeps after a load that listed some: gopls's
//! `Snapshot.meta`, `workspacePackages` and `builtin`, and what its
//! `Snapshot.load` does with the answer of `packages.Load`. Nothing
//! here checks types: where gopls would, the server says so.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::sync::Arc;

use gosyntax::literal::quote;

use super::client::Level;
use super::head::Regroup;
use super::server::Server;
use super::session::Session;
use super::view::{self, View};
use crate::load::Loaded;
use crate::metadata::{
    self, Bounds, Graph, Id, ModuleErrors, Package, PkgPath, Scope, of_arguments,
};
use crate::settings::Flag;
use crate::views::ViewType;

/// The packages of a view.
#[derive(Debug, Default)]
pub struct Packages {
    /// Every package a load of the view found.
    pub graph: Graph,
    /// Those of them that are the user's own, in the order of their
    /// IDs, each with the path gopls loads it by.
    pub workspace: Vec<(Id, PkgPath)>,
    /// The URI of the file of the package `builtin`, once a load
    /// listed it.
    pub builtin: Option<Box<str>>,
    /// Whether a package of the graph has an error of its own.
    pub erring: bool,
    /// Whether a package of the graph imports one that is missing.
    pub lacking: bool,
    /// The packages a change dropped from the graph that the `go`
    /// command is yet to be asked for again, by their IDs, each with
    /// the paths to ask for: gopls's `shouldLoad`. None of them is in
    /// the graph.
    pub stale: BTreeMap<Id, Vec<PkgPath>>,
}

/// Whether `package` imports a package that is missing.
fn lacks(package: &Package) -> bool {
    package.deps_by_imp_path.iter().any(|to| to.to.is_none())
}

/// The paths to ask the `go` command for when `package` is stale:
/// its own, and that of the package it is a test of when that is
/// another. None for a package made for a file.
fn to_ask(package: &Package) -> Vec<PkgPath> {
    if of_arguments(package.id.as_str()) {
        return Vec::new();
    }
    let (path, tested) = (&package.pkg_path, &package.for_test);
    let more = (!tested.as_str().is_empty() && tested != path).then(|| tested.clone());
    std::iter::once(path.clone()).chain(more).collect()
}

/// Whether `package` is made for the test of another package and is
/// neither that package with its test files nor the test outside it:
/// a package between the two, which the test sees with the package
/// under test as it is in the test. gopls's
/// `IsIntermediateTestVariant`.
pub fn between(package: &Package) -> bool {
    let (path, tested) = (package.pkg_path.as_str(), package.for_test.as_str());
    !tested.is_empty() && tested != path && path.strip_suffix("_test") != Some(tested)
}

impl Packages {
    /// Takes `graph` in place of the graph.
    fn graph_is(&mut self, graph: Graph) {
        let packages = graph.packages();
        self.erring = packages.iter().any(|package| !package.errors.is_empty());
        self.lacking = packages.iter().any(|package| lacks(package));
        self.graph = graph;
    }

    /// Whether the package with the ID `id` is the user's own.
    pub fn works_on(&self, id: &Id) -> bool {
        let found = self.workspace.binary_search_by(|(known, _)| known.cmp(id));
        found.is_ok()
    }

    /// The package gopls takes for the one of the file `uri`: of its
    /// packages that are not made for the test of another package,
    /// the one with the fewest files for the compiler. gopls's
    /// `NarrowestMetadataForFile`.
    pub fn narrowest(&self, uri: &str) -> Option<&Package> {
        let variants = self.variants(uri).into_iter();
        variants
            .map(|package| &**package)
            .find(|package| !between(package))
    }

    /// The packages of the file `uri`, those with fewer files for the
    /// compiler first, and of two with as many the one that is not
    /// made for the test of another package: what gopls's
    /// `MetadataForFile` answers once the `go` command was asked.
    pub fn variants(&self, uri: &str) -> Vec<&Arc<Package>> {
        let mut variants: Vec<&Arc<Package>> = self.graph.for_file(uri).collect();
        // Go sorts so few packages in place, one after the other, so
        // equal ones keep their order.
        variants.sort_by_key(|package| (package.compiled_go_files.len(), between(package)));
        variants
    }

    /// Puts into `hit` the packages with a file in the directory of
    /// the file `uri`, under whatever name the directory goes there:
    /// what Go's `os.SameFile` says of the two. A file in a directory
    /// that cannot be looked at is beside none. Half of gopls's
    /// `invalidatedPackageIDs`.
    fn beside(&self, uri: &str, hit: &mut BTreeSet<Id>) {
        let dir_of = |uri: &str| protocol::dir_path(uri).unwrap_or_default();
        let dir = dir_of(uri);
        let Some(mine) = view::identity(&dir) else {
            return;
        };
        // Whether each directory seen is that of the file.
        let mut seen = BTreeMap::new();
        for file in self.graph.files() {
            let other = dir_of(file.as_str());
            let same = seen
                .entry(other)
                .or_insert_with_key(|other| view::identity(other).as_ref() == Some(&mine));
            if *same {
                let of_file = self.graph.for_file(file.as_str());
                hit.extend(of_file.map(|package| package.id.clone()));
            }
        }
    }

    /// Puts into `hit` the packages gopls drops from the graph after
    /// a change that did `shift` to the file `uri`: the packages of
    /// the file, and those of the files beside it when the file has
    /// none or may have another now. Its `invalidatedPackageIDs` for
    /// a file whose packages are asked for again.
    pub fn hit_by(&self, uri: &str, shift: Regroup, hit: &mut BTreeSet<Id>) {
        if shift == Regroup::Stays {
            return;
        }
        let mut of_file = self.graph.for_file(uri).peekable();
        let known = of_file.peek().is_some();
        hit.extend(of_file.map(|package| package.id.clone()));
        if !known || shift == Regroup::Moves {
            self.beside(uri, hit);
        }
    }

    /// The packages with an error of their own, which a file that
    /// lost an import may mend.
    pub fn with_errors(&self) -> impl Iterator<Item = &Id> {
        let erring = self.erring.then_some(self.graph.packages());
        let packages = erring.into_iter().flatten();
        packages
            .filter(|package| !package.errors.is_empty())
            .map(|package| &package.id)
    }

    /// The packages that import one that is missing, which a file
    /// that came may mend.
    pub fn with_gaps(&self) -> impl Iterator<Item = &Id> {
        let lacking = self.lacking.then_some(self.graph.packages());
        let packages = lacking.into_iter().flatten();
        packages
            .filter(|package| lacks(package))
            .map(|package| &package.id)
    }

    /// Drops the packages `direct` from the graph, and with them
    /// every package that imports one of them, however far. Each is
    /// then to be asked for again by its path, and one built for the
    /// test of another package by the path of that package too, but
    /// for the packages the `go` command made for a file. Returns
    /// whether a package went. What gopls's `Snapshot.clone` does
    /// with the packages a change makes stale.
    pub fn lose(&mut self, direct: &BTreeSet<Id>) -> bool {
        let graph = &self.graph;
        let found = direct.iter().filter_map(|id| graph.package(id.as_str()));
        let mut next: Vec<&Arc<Package>> = found.collect();
        let mut gone: BTreeSet<&Id> = BTreeSet::new();
        while let Some(package) = next.pop() {
            if gone.insert(&package.id) {
                next.extend(graph.imported_by(package.id.as_str()));
                let paths = to_ask(package);
                let asked = (!paths.is_empty()).then(|| (package.id.clone(), paths));
                self.stale.extend(asked);
            }
        }
        if gone.is_empty() {
            return false;
        }
        let rest = graph.without(|id| gone.contains(id));
        self.graph_is(rest);
        true
    }

    /// The paths to ask the `go` command for so that it lists the
    /// stale packages again, each once, in the order of the IDs of
    /// the packages: the scopes of gopls's `reloadWorkspace`.
    pub fn paths_to_ask(&self) -> Vec<&PkgPath> {
        let mut paths: Vec<&PkgPath> = Vec::new();
        for path in self.stale.values().flatten() {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        paths
    }
}

/// Why a load failed.
#[derive(Debug)]
pub enum Stopped {
    /// The `go` command listed nothing that gopls takes.
    Nothing,
    /// Anything else, in the words of gopls.
    Because(String),
    /// The `go` command could not load modules. The packages it
    /// listed are in the graph all the same.
    Modules(ModuleErrors),
}

impl Stopped {
    /// The error of the load.
    pub fn text(&self) -> String {
        match self {
            Self::Nothing => metadata::NOTHING.to_owned(),
            Self::Because(error) => error.clone(),
            Self::Modules(errors) => errors.text(),
        }
    }
}

/// What a load leaves for its view.
#[derive(Debug, Default)]
pub struct Landed {
    /// The graph with the packages the load found, if it found one
    /// the view did not have.
    pub graph: Option<Graph>,
    /// The URI of the file of the package `builtin`, if the load
    /// listed it.
    pub builtin: Option<Box<str>>,
    /// The URIs of the files gopls read because the load found their
    /// packages: those the compiler gets.
    pub read: Vec<Box<str>>,
    /// Why the load failed.
    pub error: Option<Stopped>,
}

impl Landed {
    /// A load that failed with `error` before it found a package.
    pub fn failed(error: String) -> Self {
        Self {
            error: Some(Stopped::Because(error)),
            ..Self::default()
        }
    }
}

/// What a load asked for, as far as its packages go.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    /// The number of the load.
    pub id: u32,
    /// Whether it asked for one file that is a program of its own.
    pub standalone: bool,
    /// The queries that asked for a whole module, each with the path
    /// of the module.
    pub modules: &'a [(String, String)],
}

/// Works out what the packages `loaded`, the answer to `asked`, leave
/// for `view`, and logs what gopls logs of them with the setting
/// `verboseOutput`: its `Snapshot.load` after `packages.Load`.
pub fn land<W: Write>(
    server: &Server<W>,
    view: &View,
    loaded: &Loaded,
    asked: &Asked<'_>,
) -> Landed {
    let root = protocol::path_of(&view.definition.root).unwrap_or_default();
    let scope = Scope {
        dir: &root,
        standalone: asked.standalone,
        modules: asked.modules,
        filter: &view.filter,
    };
    let built = metadata::build(loaded, &scope);
    let verbose = view.folder.settings.flag(Flag::VERBOSE_OUTPUT);
    let name = format!("go/packages.Load #{}", asked.id);
    let told = built.told.iter().filter(|_| verbose);
    for package in told.filter_map(|&at| loaded.packages.get(at)) {
        let (id, files) = (quote(&package.id), package.compiled_go_files.join(" "));
        let text = format!("{name}{}\n\tpackage={id}\n\tfiles=[{files}]", view.labels());
        server.link.log(Level::Info, &text);
    }
    let mut landed = Landed {
        builtin: built
            .builtin
            .map(|file| protocol::uri_from_path(&file).into()),
        ..Landed::default()
    };
    let found = match built.outcome {
        Ok(found) => found,
        Err(error) if error == metadata::NOTHING => {
            landed.error = Some(Stopped::Nothing);
            return landed;
        }
        Err(error) => {
            landed.error = Some(Stopped::Because(error));
            return landed;
        }
    };
    // gopls keeps the packages it has.
    let graph = &view.packages.graph;
    let unknown = |package: &Package| graph.package(package.id.as_str()).is_none();
    let new: Vec<Package> = found.packages.into_iter().filter(unknown).collect();
    if verbose {
        let text = format!("{name}: updating metadata for {} packages", new.len());
        server.link.log(Level::Info, &text);
    }
    let compiled = new.iter().flat_map(|package| &package.compiled_go_files);
    landed.read = compiled.map(|uri| uri.as_str().into()).collect();
    if !new.is_empty() {
        landed.graph = Some(graph.with(new));
    }
    landed.error = found.module_errors.map(Stopped::Modules);
    landed
}

/// Works out anew which packages of `view` are the user's own, for
/// the files that are open in `session`: gopls's
/// `computeWorkspacePackagesLocked`, which it calls after every load
/// and whenever a file was opened or closed.
pub fn reckon(session: &Session, view: &mut View) {
    if view.packages.graph.packages().is_empty() {
        view.packages.workspace.clear();
        return;
    }
    let open: Vec<&str> = session.open().map(|(uri, _)| uri).collect();
    let none = BTreeSet::new();
    let kind = view.definition.kind;
    let bounds = Bounds {
        source: session,
        open: &open,
        filter: &view.filter,
        by_modules: matches!(kind, ViewType::GoMod | ViewType::GoWork),
        expand: view.folder.settings.flag(Flag::EXPAND_WORKSPACE_TO_MODULE),
        modules: view.definition.modules.as_ref().unwrap_or(&none),
    };
    view.packages.workspace = metadata::workspace_packages(&view.packages.graph, &bounds);
}

/// Gives `view` what a load left for it, `landed`.
pub fn take(session: &Session, view: &mut View, landed: Landed) {
    if landed.builtin.is_some() {
        view.packages.builtin = landed.builtin;
    }
    view.read.extend(landed.read);
    if let Some(graph) = landed.graph {
        // A package that is back is no longer to be asked for.
        let stale = &mut view.packages.stale;
        stale.retain(|id, _| graph.package(id.as_str()).is_none());
        view.packages.graph_is(graph);
        reckon(session, view);
    }
}

#[cfg(test)]
mod tests {
    use super::Packages;
    use crate::metadata::{Graph, Package};

    /// The package of a file is the one with the fewest files, and of
    /// two with as many the one whose ID comes first. A package built
    /// for the test of another package is none, but a package built
    /// for its own test is, and so is the package of its outside
    /// tests. A file without a package has none.
    #[test]
    fn the_package_of_a_file_has_the_fewest_files() {
        let (a, b, c) = ("file:///a.go", "file:///b.go", "file:///c.go");
        let package = Package::plain;
        let both = |files: &[&str], other: Package| vec![package("p", "", files), other];
        let cases = [
            (both(&[a, b], package("q", "", &[a])), Some("q")),
            (both(&[a], package("q", "", &[a, b])), Some("p")),
            (both(&[a, b], package("q", "", &[a, c])), Some("p")),
            (both(&[a, b], package("p [z.test]", "z", &[a])), Some("p")),
            (
                both(&[a, b], package("p [p.test]", "p", &[a])),
                Some("p [p.test]"),
            ),
            (both(&[b], package("p_test [p.test]", "p", &[b, c])), None),
            (
                both(&[b, c], package("p_test [p.test]", "p", &[a])),
                Some("p_test [p.test]"),
            ),
        ];
        for (packages, want) in cases {
            let mut kept = Packages::default();
            kept.graph_is(Graph::default().with(packages.clone()));
            let found = kept.narrowest(a).map(|package| package.id.as_str());
            assert_eq!(found, want, "{packages:?}");
        }
    }

    /// The packages of a file come with the fewest files first, and
    /// of two with as many the one built for the test of another
    /// package last, whatever their IDs.
    #[test]
    fn the_packages_of_a_file_end_with_the_one_built_for_another_test() {
        let a = "file:///a.go";
        let package = Package::plain;
        let packages = vec![
            package("a [z.test]", "z", &[a]),
            package("b", "", &[a]),
            package("c [c.test]", "c", &[a, "file:///a_test.go"]),
        ];
        let mut kept = Packages::default();
        kept.graph_is(Graph::default().with(packages));
        let found = kept.variants(a);
        let ids: Vec<&str> = found.iter().map(|package| package.id.as_str()).collect();
        assert_eq!(ids, ["b", "a [z.test]", "c [c.test]"]);
    }
}
