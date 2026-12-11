//! What the `go` command checks once the module loader has found every
//! package. For a main module that is alone it is whether the `go.mod`
//! file would have to change: Go's `updateRequirements` for a command
//! that may not write the file. Where it would, the `go` command
//! stops. A main module older than Go 1.17 is held to less: a package
//! may come from a module that the file does not name, and only a
//! package of the main module that imports from one gets an error.
//! A workspace has no such check. There the `go` command notes
//! which modules the main modules import from, and reads the graph for
//! the hashes it keeps.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::files::Files;
use super::gomod::Module;
use super::modcache::Release;
use super::modgraph::Graph as ModuleGraph;
use super::modules::{Spot, Trouble, graph, graph_first, graph_if_read, spot_check};
use super::needs::{NeedsGo, Step};
use super::package::Owner;
use super::replace::Target;
use super::resolve::Graph;
use super::session::Session;

/// The packages that Go's pattern `all` names: those of the main module
/// that were found, the packages of its `tool` lines, `tools`, that
/// were found, what they import, and with `-test` what the tests of
/// the packages of the command line, `roots`, import where those are
/// in the main module.
fn in_all<'g>(graph: &'g Graph, roots: &[Box<str>], tools: &'g [Box<str>]) -> HashSet<&'g str> {
    let is_of_main = |owner: Owner| matches!(owner, Owner::Main(_));
    let of_main = graph.owners().filter(|(_, owner)| is_of_main(*owner));
    let mut pending: Vec<&str> = of_main.map(|(path, _)| path).collect();
    pending.extend(tools.iter().map(|path| &**path));
    for root in roots.iter().filter(|root| is_of_main(graph.owner(root))) {
        let tested = graph.edges(root).into_iter();
        pending.extend(tested.flat_map(|edges| edges.test_imports.iter().map(|path| &**path)));
    }
    let mut all: HashSet<&str> = HashSet::new();
    while let Some(path) = pending.pop() {
        if all.insert(path) {
            let edges = graph.edges(path).into_iter();
            pending.extend(edges.flat_map(|edges| edges.imports.iter().map(|path| &**path)));
        }
    }
    all
}

/// The modules whose `go.mod` files the `go` command checks against the
/// main module's: those of the packages of `all` and of the command
/// line. Such a module must be one that the main module requires.
fn checked<F: Files>(
    session: &Session<'_, F>,
    graph: &Graph,
    roots: &[Box<str>],
) -> Step<Vec<Release>> {
    let tools = session
        .mains
        .single()
        .map_or(&[][..], |module| &module.tools);
    let all = in_all(graph, roots, tools);
    let named = roots.iter().map(|root| &**root);
    let mut places: Vec<usize> = all
        .into_iter()
        .chain(named)
        .filter_map(|path| match graph.owner(path) {
            Owner::Required(place) => Some(place),
            Owner::None | Owner::Main(_) => None,
        })
        .collect();
    places.sort_unstable();
    places.dedup();
    let used = session.modules.all_used();
    let releases = places.into_iter().filter_map(|place| used.get(place));
    releases
        .map(|release| {
            let is_root = session.modules.root_version(&release.path).is_some();
            is_root.then(|| release.clone()).ok_or(NeedsGo::Stops)
        })
        .collect()
}

/// Whether `module` requires itself at two versions. The `go` command
/// passes over a requirement of the module itself when it selects
/// versions, but it writes one line for a path, so it wants such a
/// file changed.
fn requires_itself_twice(module: &Module) -> bool {
    let own = module
        .roots
        .iter()
        .filter(|root| root.release.path == module.path);
    let mut versions = own.map(|root| &root.release.version);
    versions
        .next()
        .is_some_and(|first| versions.any(|version| version != first))
}

/// Go's `spotCheckRoots` for the modules `spot`, which packages came
/// from, where the graph is not read. The `go` command checks their
/// `go.mod` files, and reads the graph where one asks for more than
/// the main module does. The graph then selects that version, which
/// is not the one of the main module's `go.mod`, so the file would
/// change. A file that asks for the main module itself fails the
/// check and changes nothing: the graph is read, any trouble with it
/// stops the `go` command, and else the graph is the answer.
fn spot_checked<F: Files>(
    session: &mut Session<'_, F>,
    spot: &[Release],
) -> Step<Option<Rc<ModuleGraph>>> {
    let mut names_main = false;
    for release in spot {
        match spot_check(session, release)? {
            Spot::Fails => return Err(NeedsGo::Stops),
            Spot::NamesMain => names_main = true,
            Spot::Passes => {}
        }
    }
    if !names_main {
        return Ok(None);
    }
    let read = graph(session)?;
    if read.trouble().is_some() {
        return Err(NeedsGo::Stops);
    }
    Ok(Some(read))
}

/// Go's error for the package `path` that imports `import` from the
/// module `release`, which only a required module names.
fn implicit_text(path: &str, import: &str, release: &Release) -> String {
    format!(
        "package {path} imports {import} from implicitly required module; \
         to add missing requirements, run:\n\tgo get {}@{}",
        release.path, release.version
    )
}

/// The module of the module cache that `found` has the package
/// `import` in, or `None` for one in no such module.
fn imported_from<'s, F: Files>(
    session: &'s Session<'_, F>,
    found: &Graph,
    import: &str,
) -> Step<Option<&'s Release>> {
    let Owner::Required(place) = found.owner(import) else {
        return Ok(None);
    };
    session
        .modules
        .all_used()
        .get(place)
        .ok_or(NeedsGo::Internal)
        .map(Some)
}

/// Go's error for the package `path` over the first of `imports`
/// that is in a module which the main module does not require: what
/// Go's `updateRequirements` gives the importing package in a main
/// module that is alone and older than Go 1.17. It marks the module of
/// every import after that one as required directly, so a second
/// import from a module that the main module does not name makes the
/// `go.mod` file need a change, which stops the `go` command.
fn first_implicit<F: Files>(
    session: &Session<'_, F>,
    found: &Graph,
    path: &str,
    imports: &[Box<str>],
) -> Step<Option<String>> {
    let mut first = None;
    for import in imports {
        let Some(release) = imported_from(session, found, import)? else {
            continue;
        };
        // A module that the main module requires at another version
        // than the graph selects stops the `go` command anyway.
        if session.modules.root_version(&release.path).is_some() {
            continue;
        }
        if first.is_some() {
            return Err(NeedsGo::Stops);
        }
        first = Some(implicit_text(path, import, release));
    }
    Ok(first)
}

/// Gives each package of the main modules in `found` the error that
/// `judge` finds for it, if any.
fn refuse_mains(
    found: &mut Graph,
    judge: impl Fn(&Graph, &str) -> Step<Option<String>>,
) -> Step<()> {
    let mut refused: Vec<Box<str>> = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    let of_main = found
        .owners()
        .filter(|(_, owner)| matches!(owner, Owner::Main(_)));
    for (path, _) in of_main {
        if let Some(text) = judge(found, path)? {
            refused.push(path.into());
            texts.push(text);
        }
    }
    for (path, text) in refused.iter().zip(texts) {
        found.refuse(path, text);
    }
    Ok(())
}

/// What the `go` command checks for a main module that is alone and
/// older than Go 1.17, once it has found the packages `found` with the
/// whole graph: Go's `updateRequirements` there. A package of the main
/// module that imports from a module which only a required module
/// names gets Go's error for it. The imports of its tests are held to
/// the same rule, but their error never shows.
fn check_imports<F: Files>(session: &Session<'_, F>, found: &mut Graph) -> Step<()> {
    refuse_mains(found, |found, path| {
        let Some(edges) = found.edges(path) else {
            return Ok(None);
        };
        first_implicit(session, found, path, &edges.test_imports)?;
        first_implicit(session, found, path, &edges.imports)
    })
}

/// What the `go` command checks where it builds from the vendor
/// directory, once it has found the packages `found`: a package of the
/// main module that imports from a module at another version than the
/// main module requires, which `vendor/modules.txt` can say, gets Go's
/// error for the first such import.
fn check_vendored_imports<F: Files>(session: &Session<'_, F>, found: &mut Graph) -> Step<()> {
    refuse_mains(found, |found, path| {
        let imports = found.edges(path).map_or(&[][..], |edges| &edges.imports);
        for import in imports {
            let Some(release) = imported_from(session, found, import)? else {
                continue;
            };
            if session.modules.root_version(&release.path) != Some(&*release.version) {
                return Ok(Some(implicit_text(path, import, release)));
            }
        }
        Ok(None)
    })
}

/// The graph that says which version of each module is selected once
/// the packages `found` are known for the packages of the command
/// line, `roots`, or `None` where the `go` command does not read it.
/// For a main module older than Go 1.17 it has the graph already. For
/// any other, every module that a package of `all` or of the command
/// line is in must be one the `go.mod` file requires, and the graph is
/// read only where Go's spot check of those modules asks for it.
fn selection<F: Files>(
    session: &mut Session<'_, F>,
    found: &mut Graph,
    roots: &[Box<str>],
) -> Step<Option<Rc<ModuleGraph>>> {
    if let Some(whole) = graph_first(session)? {
        check_imports(session, found)?;
        return Ok(Some(whole));
    }
    let spot = checked(session, found, roots)?;
    if session.mains.vendor.used().is_some() {
        // The modules that the main module requires are the graph.
        check_vendored_imports(session, found)?;
        return Ok(None);
    }
    graph_if_read(session).map_or_else(|| spot_checked(session, &spot), |modules| Ok(Some(modules)))
}

/// Checks that every `require` line of the main module `module`, and
/// its go line, names the version that the graph `modules` selects.
/// Without the graph, a version is higher than a requirement only
/// where the file requires one module twice. A requirement of the main
/// module itself is passed over, but not by the check of a module
/// older than Go 1.17, which holds every line against the graph.
fn roots_selected<F: Files>(
    session: &Session<'_, F>,
    module: &Module,
    modules: Option<&ModuleGraph>,
) -> Step<()> {
    let is_whole = !module.is_pruned();
    let of_go = module.go_roots();
    let roots = module.roots.iter().map(|root| &root.release);
    for root in roots
        .chain(&of_go)
        .filter(|root| is_whole || root.path != module.path)
    {
        let selected = modules.map_or_else(
            || session.modules.root_version(&root.path),
            |modules| modules.selected(&root.path),
        );
        if selected != Some(&*root.version) {
            return Err(NeedsGo::Stops);
        }
    }
    Ok(())
}

/// Whether one version of the module cache stands for two module paths
/// in the build: Go's `checkMultiplePaths`, which the `go` command
/// stops over when the module loader is done. It looks at the build
/// list where the graph was read, and else at the modules that the
/// main modules require. A module counts as what a `replace` line puts
/// in its place. One directory in the place of two modules is left to
/// the `go` command when the lines are read, see `shares` in
/// `replace.rs`. The graph counts only where the walk or the check of
/// `go.mod` read it, not where the `go` command reads it afterwards
/// for the hashes it keeps. A workspace without that has its main
/// modules for roots, which never clash.
fn used_twice<F: Files>(session: &Session<'_, F>) -> bool {
    let required = || {
        let alone = session.mains.single().into_iter();
        let roots = alone.flat_map(|module| &module.roots);
        roots.map(|root| root.release.clone()).collect()
    };
    let vendored = session.mains.vendor.used();
    let listed: Vec<Release> = match (graph_if_read(session), vendored) {
        (Some(modules), _) => modules.build_list().collect(),
        (None, Some(vendored)) if vendored.for_workspace() => vendored.build_list(),
        (None, _) => required(),
    };
    let replacements = &session.mains.replacements;
    let mut first: HashMap<&Release, &str> = HashMap::with_capacity(listed.len());
    listed.iter().any(|release| {
        let source = match replacements.of(release) {
            Some(Target::Dir { .. }) => return false,
            Some(Target::Module(actual)) => actual,
            None => release,
        };
        first
            .insert(source, &release.path)
            .is_some_and(|path| *path != *release.path)
    })
}

/// What the `go` command checks of the `go.mod` file of a main module
/// that is alone before it reads Go files of the command line: Go's
/// `LoadModFile`, which looks at once at a file with a line for the
/// module itself or with two lines for one module. Two versions of
/// one module need a change, which stops the `go` command. For a
/// module older than Go 1.17 the graph is read here, where any trouble
/// with it stops the `go` command, and so does a line for the module
/// itself.
pub fn check_lines<F: Files>(session: &mut Session<'_, F>) -> Step<()> {
    let Some(module) = session.mains.single() else {
        return Ok(());
    };
    if !module.has_redundant_root() {
        return Ok(());
    }
    let whole = graph_first(session)?;
    roots_selected(session, session.main()?, whole.as_deref())
}

/// Checks that the `go.mod` file of the main module needs no change for
/// the packages that `found` has for the packages of the command
/// line, `roots`: Go's `updateRoots` for a command that may not write
/// the file. No `go.mod` file that was read asks for a higher version
/// of a module than the file does.
pub fn check_requirements<F: Files>(
    session: &mut Session<'_, F>,
    found: &mut Graph,
    roots: &[Box<str>],
) -> Step<()> {
    let modules = selection(session, found, roots)?;
    let module = session.main()?;
    roots_selected(session, module, modules.as_deref())?;
    if requires_itself_twice(module) || session.mains.needs_change || used_twice(session) {
        return Err(NeedsGo::Stops);
    }
    if found.has_stray() && session.mains.vendor.used().is_none() {
        // The graph is read for its files alone. One that does not
        // match `go.sum` stops the `go` command, and it downloads one
        // that is missing. Any other trouble with it goes unsaid.
        graph(session)?;
    }
    Ok(())
}

/// What the imports of the package `path` of a main module of a
/// workspace say, where `found` has what the module loader found and
/// `modules` is the graph. The place of each module of the module
/// cache that the package imports from is put into `direct`. The
/// answer is Go's error for the package where it imports from a module
/// whose `go.mod` file the graph does not hold, because only a
/// required module names it: the error of the last such import. The
/// import of a test file has none, since the `go` command never shows
/// that error.
fn implicit_import<F: Files>(
    session: &Session<'_, F>,
    found: &Graph,
    modules: &ModuleGraph,
    path: &str,
    direct: &mut Vec<usize>,
) -> Step<Option<String>> {
    let Some(edges) = found.edges(path) else {
        return Ok(None);
    };
    let plain = edges.imports.iter().map(|import| (import, false));
    let of_tests = edges.test_imports.iter().map(|import| (import, true));
    let mut last = None;
    for (import, is_of_test) in plain.chain(of_tests) {
        let Owner::Required(place) = found.owner(import) else {
            continue;
        };
        let release = session.modules.all_used().get(place);
        let release = release.ok_or(NeedsGo::Internal)?;
        if !is_of_test && !modules.has_read(release) {
            last = Some(implicit_text(path, import, release));
        }
        direct.push(place);
    }
    Ok(last)
}

/// What the `go` command does for a workspace when the module loader
/// has found the packages `found`: Go's `updateRequirements` and
/// `keepSums` there. The graph is read for every listing with a
/// package of a module, needed or not, so a `go.mod` file that is not
/// in the module cache or has no hash leaves the listing to the `go`
/// command. A module that a package of a main module imports from is
/// required directly from then on, whatever the `go.mod` files say,
/// and a package that imports from a module which only a required
/// module names gets Go's error for that.
pub fn check_workspace<F: Files>(session: &mut Session<'_, F>, found: &mut Graph) -> Step<()> {
    // The `go` command asks the graph again after the walk where the
    // walk found a package: then any trouble of the graph stops it.
    let asks_graph = found.has_owned() || found.has_stray();
    if used_twice(session) {
        // A module of the graph for a newer Go stops the `go` command
        // first where it asks the graph again, and one that it would
        // download may be such a module.
        let trouble = graph_if_read(session).and_then(|read| read.trouble());
        return Err(match trouble {
            Some(Trouble::TooNew) if asks_graph => NeedsGo::Stops,
            Some(Trouble::Download) => NeedsGo::Download,
            // The `go` command asks the checksum database for the hash.
            Some(Trouble::Sum) => NeedsGo::Sums,
            Some(Trouble::TooNew | Trouble::Unreachable) | None => NeedsGo::WorkStops,
        });
    }
    // Where it builds from the vendor directory it reads no graph and
    // notes no import: the modules there are all it has.
    if session.mains.vendor.used().is_some() || !asks_graph {
        return Ok(());
    }
    let modules = graph(session)?;
    let mut direct: Vec<usize> = Vec::new();
    let mut refused: Vec<Box<str>> = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    let of_mains = found
        .owners()
        .filter(|(_, owner)| matches!(owner, Owner::Main(_)));
    for (path, _) in of_mains {
        if let Some(text) = implicit_import(session, found, &modules, path, &mut direct)? {
            refused.push(path.into());
            texts.push(text);
        }
    }
    for place in direct {
        session.modules.import_directly(place);
    }
    for (path, text) in refused.iter().zip(texts) {
        found.refuse(path, text);
    }
    Ok(())
}
