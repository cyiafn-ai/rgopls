//! The modules that the main module requires, as the module cache holds
//! them: Go's `modfetch` as far as it reads, and `goModSummary`.
//!
//! Nothing here downloads or writes. Where the `go` command would do
//! either, or would stop, the listing is left to it.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gomodfile::File;
use gopath::join;

use super::files::{Files, Kind};
use super::gomod::{FIRST_PRUNED_GO, FIRST_STRICT_GO};
use super::mains::Mains;
use super::modcache::{Release, dir, file, has_place};
use super::modgraph::Graph;
use super::needs::{NeedsGo, Step};
use super::session::Session;
use super::sums::{Sums, go_mod_hash, is_hash_shaped};
use gover::{compare, go_line, mod_compare};

/// What a `go.mod` file starts with that an early `go` command wrote
/// for a module without one. The `go` command fetches such a file anew.
const OLD_PREFIX: &[u8] = b"//vgo 0.0.";

/// Why a module of the module cache cannot be used. The `go` command
/// gives the packages that need the module an error and goes on, so the
/// walk does the same and the listing is left to the `go` command when
/// the walk is done: something that stops the `go` command may still
/// come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trouble {
    /// `go.sum` has no line for it. In a workspace the `go` command
    /// then asks the checksum database and writes `go.work.sum`, so
    /// such a listing is left to it.
    Sum,
    /// The module cache lacks a file or the directory, which the `go`
    /// command would download.
    Download,
    /// Its `go.mod` file asks for a newer Go than the toolchain. The
    /// `go` command stops over a package with this error.
    TooNew,
}

/// What a `go.mod` file of the module cache says: Go's
/// `modFileSummary`.
#[derive(Debug)]
pub struct Summary {
    /// The version of the `go` line, as written, or `None` without one.
    pub go_version: Option<Box<str>>,
    /// What the module requires, in the order of the file. A module for
    /// Go 1.21 or later requires that Go as the module `go`.
    pub requires: Vec<Release>,
}

impl Summary {
    /// Whether the modules this one requires are all it builds with, so
    /// that their `go.mod` files need not be read: Go's `pruned`.
    pub(crate) fn is_pruned(&self) -> bool {
        self.go_version
            .as_deref()
            .is_some_and(|version| compare(version, FIRST_PRUNED_GO) != Ordering::Less)
    }
}

/// The directory of a module in the module cache, or what keeps the
/// `go` command from taking the module as it is there.
pub type Fetched = Result<Box<str>, Trouble>;

/// What the `go.mod` file of a module says, or what keeps the `go`
/// command from reading it.
pub type Read = Result<Rc<Summary>, Trouble>;

/// What is known of the modules that the main modules require.
#[derive(Debug, Default)]
pub struct Modules {
    /// The highest version of each module that the main module
    /// requires: Go's `maxRootVersion`. A workspace has none: there the
    /// `go` command asks the graph for every module.
    highest: HashMap<Box<str>, Box<str>>,
    /// The modules that a main module requires in a line without the
    /// comment `// indirect`, and in a workspace those that a package
    /// of a main module imports from: Go's `direct`.
    direct: HashSet<Box<str>>,
    /// The files with hashes, once they were needed.
    sums: Option<Sums>,
    /// The directory of each module that was looked for in the cache.
    fetched: HashMap<Release, Fetched>,
    /// The `go.mod` file of each module whose file was looked for.
    summaries: HashMap<Release, Read>,
    /// The graph of every `go.mod` file that counts, once it was needed.
    graph: Option<Rc<Graph>>,
    /// The modules that packages were found in.
    used: Vec<Release>,
    /// The worst trouble met that did not end the walk.
    owed: Option<Trouble>,
}

impl Modules {
    /// The modules of the main modules `mains`. What a main module that
    /// is alone says of Go counts as a requirement of the modules `go`
    /// and `toolchain`.
    pub(crate) fn new(mains: &Mains) -> Self {
        let mut highest: HashMap<Box<str>, Box<str>> = HashMap::new();
        let required = mains.single().into_iter().flat_map(|module| {
            let roots = module.roots.iter().map(|root| root.release.clone());
            roots.chain(module.go_roots())
        });
        for release in required {
            // The roots are sorted, so the last of a path is the highest.
            highest.insert(release.path, release.version);
        }
        let roots = mains.modules.iter().flat_map(|module| &module.roots);
        let direct = roots.filter(|root| !root.indirect);
        Self {
            highest,
            direct: direct.map(|root| root.release.path.clone()).collect(),
            ..Self::default()
        }
    }

    /// Notes that a package of a main module of a workspace imports
    /// from the module at `place` among those that packages were found
    /// in.
    pub(crate) fn import_directly(&mut self, place: usize) {
        if let Some(release) = self.used.get(place)
            && !self.direct.contains(&release.path)
        {
            self.direct.insert(release.path.clone());
        }
    }

    /// Whether `go list` says of the module `path` that it is required
    /// indirectly.
    pub(crate) fn is_indirect(&self, path: &str) -> bool {
        !self.direct.contains(path)
    }

    /// The version at which the main module requires the module `path`:
    /// Go's `rootSelected` for a module that is not the main one.
    pub(crate) fn root_version(&self, path: &str) -> Option<&str> {
        self.highest.get(path).map(|version| &**version)
    }

    /// The place of `release` among the modules that packages were
    /// found in.
    pub(crate) fn used(&mut self, release: &Release) -> usize {
        let known = self.used.iter().position(|used| used == release);
        known.unwrap_or_else(|| {
            self.used.push(release.clone());
            self.used.len().saturating_sub(1)
        })
    }

    /// The modules that packages were found in, in the order they
    /// were first met.
    pub(crate) fn all_used(&self) -> &[Release] {
        &self.used
    }

    /// Notes trouble that the `go` command answers with an error of a
    /// package.
    pub(crate) fn owe(&mut self, trouble: Trouble) {
        self.owed = self.owed.max(Some(trouble));
    }

    /// Leaves the listing to the `go` command where trouble was met
    /// that it answers with an error of a package or of a module.
    pub(crate) const fn settle(&self) -> Step<()> {
        match self.owed {
            None => Ok(()),
            Some(Trouble::Sum) => Err(NeedsGo::Sums),
            Some(Trouble::Download) => Err(NeedsGo::Download),
            Some(Trouble::TooNew) => Err(NeedsGo::Stops),
        }
    }

    /// `go.sum`, which [`read_sums`] has read, or a file without lines
    /// before that.
    pub(crate) fn sums(&self) -> &Sums {
        static NONE: std::sync::LazyLock<Sums> = std::sync::LazyLock::new(Sums::default);
        self.sums.as_ref().unwrap_or(&NONE)
    }
}

/// The contents of the file `name` with hashes, or of a file without
/// lines where there is none. The `go` command stops over a directory.
fn sum_file<F: Files>(session: &mut Session<'_, F>, name: &str) -> Step<Vec<u8>> {
    match session.tree.kind(name)? {
        Some(Kind::File) => session.tree.read(name),
        Some(Kind::Dir | Kind::Other) => Err(NeedsGo::Stops),
        None => Ok(Vec::new()),
    }
}

/// Reads the files with hashes when they were not read yet: `go.sum`
/// of the main module, or `go.work.sum` and the `go.sum` file of every
/// module of a workspace. The `go` command reads them when it first
/// looks for a hash, so a file that is not needed may be malformed.
fn read_sums<F: Files>(session: &mut Session<'_, F>) -> Step<()> {
    if session.modules.sums.is_some() {
        return Ok(());
    }
    let roots = session.mains.modules.iter();
    let mut members: Vec<String> = roots.map(|module| join(&module.root, "go.sum")).collect();
    let own = match &session.mains.work_dir {
        Some(dir) => join(dir, "go.work.sum"),
        None => members.pop().ok_or(NeedsGo::Internal)?,
    };
    let mut sums = Sums::parse(&sum_file(session, &own)?)?;
    for member in &members {
        sums.add(&sum_file(session, member)?)?;
    }
    session.modules.sums = Some(sums);
    Ok(())
}

/// Whether no file with hashes has a line for a module path and
/// version. A workspace without the line is left to the `go` command
/// when the walk is done.
fn lacks_sum<F: Files>(session: &mut Session<'_, F>, path: &str, version: &str) -> Step<bool> {
    read_sums(session)?;
    let lacks = !session.modules.sums().has(path, version);
    if lacks && session.mains.is_workspace() {
        session.modules.owe(Trouble::Sum);
    }
    Ok(lacks)
}

/// Whether the `go` command asks for the hash of a module path and
/// version before it looks into the module cache, and finds none: Go's
/// `mustHaveSums`. In a workspace it looks into the cache first.
fn lacks_sum_first<F: Files>(
    session: &mut Session<'_, F>,
    path: &str,
    version: &str,
) -> Step<bool> {
    Ok(!session.mains.is_workspace() && lacks_sum(session, path, version)?)
}

/// The directory of `release` in the module cache, where the `go`
/// command has put all files of the module there: Go's `DownloadDir`.
pub fn whole_dir<F: Files>(
    session: &mut Session<'_, F>,
    release: &Release,
) -> Step<Option<String>> {
    let cache = session.request.module_cache;
    let found = dir(cache, release);
    let is_whole = has_place(release)
        && session.tree.is_dir(&found)?
        && !session.exists(&file(cache, release, "partial"))?
        && session.exists(&file(cache, release, "ziphash"))?;
    Ok(is_whole.then_some(found))
}

/// Looks for the directory of `release` in the module cache, as Go's
/// `Download` does for a module that is there: the directory is whole,
/// and the hash that was written beside it is the one of `go.sum`.
fn find_dir<F: Files>(session: &mut Session<'_, F>, release: &Release) -> Step<Fetched> {
    let cache = session.request.module_cache;
    if !has_place(release) {
        return Err(NeedsGo::ModuleCache(dir(cache, release).into()));
    }
    let Some(found) = whole_dir(session, release)? else {
        return Ok(Err(Trouble::Download));
    };
    let hash_file = file(cache, release, "ziphash");
    if !session.tree.is_file(&hash_file)? {
        return Err(NeedsGo::Stops);
    }
    let data = session.tree.read(&hash_file)?;
    let text = String::from_utf8_lossy(&data);
    let hash = text.trim();
    if !is_hash_shaped(hash) {
        // The `go` command then hashes the archive it downloaded, and
        // stops where it has none.
        let has_archive = session.exists(&file(cache, release, "zip"))?;
        return Err(if has_archive {
            NeedsGo::ModuleCache(hash_file.into())
        } else {
            NeedsGo::Stops
        });
    }
    if lacks_sum(session, &release.path, &release.version)? {
        return Ok(Err(Trouble::Sum));
    }
    let sums = session.modules.sums();
    sums.check(&release.path, &release.version, hash)?;
    let go_mod = join(&found, "go.mod");
    match session.tree.kind(&go_mod)? {
        Some(Kind::File) => {
            let wanted = go_line(&session.tree.read(&go_mod)?);
            if compare(&wanted, session.request.toolchain.version) == Ordering::Greater {
                return Ok(Err(Trouble::TooNew));
            }
        }
        Some(Kind::Dir | Kind::Other) => return Err(NeedsGo::ModuleCache(go_mod.into())),
        None => {}
    }
    Ok(Ok(found.into()))
}

/// The directory of `release` in the module cache: Go's `fetch` for a
/// module that is not the main one.
pub fn fetch<F: Files>(session: &mut Session<'_, F>, release: &Release) -> Step<Fetched> {
    if lacks_sum_first(session, &release.path, &release.version)? {
        return Ok(Err(Trouble::Sum));
    }
    if let Some(known) = session.modules.fetched.get(release) {
        return Ok(known.clone());
    }
    let found = find_dir(session, release)?;
    session
        .modules
        .fetched
        .insert(release.clone(), found.clone());
    Ok(found)
}

/// The key of the line that `go.sum` has for the `go.mod` file of a
/// version.
pub fn go_mod_key(version: &str) -> String {
    format!("{version}/go.mod")
}

/// Reads the `go.mod` file of `release` from the module cache: Go's
/// `rawGoModSummary` with the checks of `goModSummary` after it.
fn read_summary<F: Files>(
    session: &mut Session<'_, F>,
    release: &Release,
) -> Step<Result<Summary, Trouble>> {
    let cache = session.request.module_cache;
    let name = file(cache, release, "mod");
    if !has_place(release) {
        return Err(NeedsGo::ModuleCache(name.into()));
    }
    if !session.tree.is_file(&name)? {
        return Ok(Err(Trouble::Download));
    }
    let data = session.tree.read(&name)?;
    if data.starts_with(OLD_PREFIX) {
        return Ok(Err(Trouble::Download));
    }
    let version = go_mod_key(&release.version);
    if lacks_sum(session, &release.path, &version)? {
        return Ok(Err(Trouble::Sum));
    }
    let sums = session.modules.sums();
    sums.check(&release.path, &version, &go_mod_hash(&data))?;
    // The `go` command reads the file with a parser that passes over
    // what only a main module may say. Where the two parsers may differ
    // the file is left to it.
    let unread =
        || NeedsGo::DependencyGoMod(format!("{}@{}", release.path, release.version).into());
    let parsed = File::parse("go.mod", &data).ok().ok_or_else(unread)?;
    let text = |text| {
        str::from_utf8(parsed.syntax.text(text))
            .ok()
            .ok_or_else(unread)
    };
    let declared = parsed.module.map(|module| text(module.value)).transpose()?;
    if declared != Some(&*release.path) {
        return Err(unread());
    }
    let go_version = parsed.go.map(|go| text(go.value)).transpose()?;
    let mut requires = Vec::with_capacity(parsed.requires.len().saturating_add(1));
    for require in &parsed.requires {
        let (path, version) = (text(require.module.path)?, text(require.module.version)?);
        requires.push(Release::new(path, version));
    }
    let strict = go_version.filter(|go| compare(go, FIRST_STRICT_GO) != Ordering::Less);
    if let Some(go) = strict {
        requires.push(Release::new("go", go));
        if compare(go, session.request.toolchain.version) == Ordering::Greater {
            return Ok(Err(Trouble::TooNew));
        }
    }
    Ok(Ok(Summary {
        go_version: go_version.map(Box::from),
        requires,
    }))
}

/// What the `go.mod` file of `release` says: Go's `goModSummary` for a
/// module that is not the main one.
pub fn summary<F: Files>(session: &mut Session<'_, F>, release: &Release) -> Step<Read> {
    if lacks_sum_first(session, &release.path, &go_mod_key(&release.version))? {
        return Ok(Err(Trouble::Sum));
    }
    if let Some(known) = session.modules.summaries.get(release) {
        return Ok(known.clone());
    }
    let read = read_summary(session, release)?.map(Rc::new);
    session
        .modules
        .summaries
        .insert(release.clone(), read.clone());
    Ok(read)
}

/// What a module that stands for a version of Go requires: nothing, or
/// for the module `go` the toolchain of that version.
pub fn toolchain_summary(release: &Release) -> Summary {
    let is_strict =
        &*release.path == "go" && compare(&release.version, FIRST_STRICT_GO) != Ordering::Less;
    let toolchain = Release::new("toolchain", &format!("go{}", release.version));
    Summary {
        go_version: None,
        requires: if is_strict {
            vec![toolchain]
        } else {
            Vec::new()
        },
    }
}

/// The graph of the `go.mod` files, read when it is first needed: Go's
/// `Requirements.Graph`.
pub fn graph<F: Files>(session: &mut Session<'_, F>) -> Step<Rc<Graph>> {
    if let Some(graph) = &session.modules.graph {
        return Ok(Rc::clone(graph));
    }
    let graph = Rc::new(Graph::read(session)?);
    if graph.downloads() {
        // What the `go` command finds below a file that it downloads is
        // unknown, whoever asked for the graph and whatever for.
        session.modules.owe(Trouble::Download);
    }
    session.modules.graph = Some(Rc::clone(&graph));
    Ok(graph)
}

/// The graph, when something has made the loader read it.
pub fn graph_if_read<F: Files>(session: &Session<'_, F>) -> Option<Rc<Graph>> {
    session.modules.graph.clone()
}

/// Whether `release` is the version that the main module requires of
/// its path, and no other module's `go.mod` file is known to ask for
/// more: Go's spot check of one root, which fails as well when the file
/// cannot be read.
pub fn passes_spot_check<F: Files>(session: &mut Session<'_, F>, release: &Release) -> Step<bool> {
    let Ok(summary) = summary(session, release)? else {
        return Ok(false);
    };
    let is_low = |required: &Release| {
        let root = session.modules.root_version(&required.path);
        root.is_some_and(|root| {
            mod_compare(&required.path, root, &required.version) == Ordering::Less
        })
    };
    Ok(!summary.requires.iter().any(is_low))
}
