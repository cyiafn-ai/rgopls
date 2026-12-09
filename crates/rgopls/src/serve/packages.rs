//! The packages a view keeps after a load that listed some: gopls's
//! `Snapshot.meta`, `workspacePackages` and `builtin`, and what its
//! `Snapshot.load` does with the answer of `packages.Load`. Nothing
//! here checks types: where gopls would, the server says so.

use std::collections::BTreeSet;
use std::io::Write;

use gosyntax::literal::quote;

use super::client::Level;
use super::head::Regroup;
use super::server::Server;
use super::session::Session;
use super::view::{self, View};
use crate::load::Loaded;
use crate::metadata::{self, Bounds, Graph, Id, ModuleErrors, Package, PkgPath, Scope};
use crate::settings::Flag;
use crate::views::ViewType;

/// What is logged where gopls would check the types of a package.
pub const UNCHECKED: &str = "rgopls: checking the types of packages is not built yet";

/// What is logged where gopls would drop packages from the graph of a
/// view after a change and ask the `go` command for them again.
pub const UNSETTLED: &str = "rgopls: changes to the files of loaded packages are not built yet";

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
}

impl Packages {
    /// Takes `graph` in place of the graph.
    fn graph_is(&mut self, graph: Graph) {
        let packages = graph.packages();
        self.erring = packages.iter().any(|package| !package.errors.is_empty());
        let lacks = |package: &Package| package.deps_by_imp_path.iter().any(|to| to.to.is_none());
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
        let between = |package: &&Package| {
            let (path, tested) = (package.pkg_path.as_str(), package.for_test.as_str());
            !tested.is_empty() && tested != path && path.strip_suffix("_test") != Some(tested)
        };
        let of_file = self.graph.for_file(uri).map(|package| &**package);
        // Of two with as many files the first stays first.
        of_file
            .filter(|package| !between(package))
            .min_by_key(|package| package.compiled_go_files.len())
    }

    /// Whether a package has a file in the directory of the file
    /// `uri`, under whatever name the directory goes there: what
    /// Go's `os.SameFile` says of the two. A file in a directory that
    /// cannot be looked at is beside none. Half of gopls's
    /// `invalidatedPackageIDs`.
    fn is_beside(&self, uri: &str) -> bool {
        let dir_of = |uri: &str| protocol::dir_path(uri).unwrap_or_default();
        let dir = dir_of(uri);
        let Some(mine) = view::identity(&dir) else {
            return false;
        };
        let mut seen = BTreeSet::new();
        self.graph.files().any(|file| {
            let other = dir_of(file.as_str());
            other == dir
                || (!seen.contains(&other) && {
                    let same = view::identity(&other).as_ref() == Some(&mine);
                    seen.insert(other);
                    same
                })
        })
    }

    /// Whether gopls would drop packages from the graph after a
    /// change that did `shift` to the file `uri`: the packages of the
    /// file, and those of the files beside it when the file has none
    /// or may have another now. Its `invalidatedPackageIDs` for a
    /// file whose packages are asked for again.
    pub fn loses(&self, uri: &str, shift: Regroup) -> bool {
        if shift == Regroup::Stays {
            return false;
        }
        let known = self.graph.for_file(uri).next().is_some();
        known || self.is_beside(uri)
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
        view.packages.graph_is(graph);
        reckon(session, view);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gotypes::Sizes;

    use super::Packages;
    use crate::metadata::{Graph, Id, Package, PkgPath, Uri};

    /// The package `id`, built for the test of the package `tested`
    /// if that is not empty, with the files `files` for the compiler.
    fn package(id: &str, tested: &str, files: &[&str]) -> Package {
        let path = id.split(' ').next().unwrap_or(id);
        let uris = files.iter().map(|file| Uri::of(&Arc::from(*file)));
        Package {
            id: Id::of(&Arc::from(id)),
            pkg_path: PkgPath::of(&Arc::from(path)),
            name: "a".into(),
            go_files: Vec::new(),
            compiled_go_files: uris.collect(),
            ignored_files: Vec::new(),
            other_files: Vec::new(),
            asm_files: Vec::new(),
            for_test: PkgPath::of(&Arc::from(tested)),
            sizes: Sizes::of("gc", "amd64").unwrap(),
            errors: Vec::new(),
            deps_by_imp_path: Vec::new(),
            deps_by_pkg_path: Vec::new(),
            module: None,
            deps_errors: Vec::new(),
            load_dir: Arc::from("/"),
            standalone: false,
        }
    }

    /// The package of a file is the one with the fewest files, and of
    /// two with as many the one whose ID comes first. A package built
    /// for the test of another package is none, but a package built
    /// for its own test is, and so is the package of its outside
    /// tests. A file without a package has none.
    #[test]
    fn the_package_of_a_file_has_the_fewest_files() {
        let (a, b, c) = ("file:///a.go", "file:///b.go", "file:///c.go");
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
}
