//! What the `go` command checks of the `go.mod` file once the module
//! loader has found every package: Go's `updateRequirements` for a
//! command that may not write the file. Where the file would have to
//! change, the `go` command stops.

use std::collections::HashSet;

use super::files::Files;
use super::modcache::Release;
use super::modules::{graph, graph_if_read, passes_spot_check};
use super::needs::{NeedsGo, Step};
use super::package::Owner;
use super::resolve::Graph;
use super::session::Session;

/// The packages that Go's pattern `all` names: those of the main module
/// that were found, what they import, and with `-test` what the tests
/// of the packages of the command line, `roots`, import where those
/// are in the main module.
fn in_all<'g>(graph: &'g Graph, roots: &[Box<str>]) -> HashSet<&'g str> {
    let is_of_main = |owner: Owner| matches!(owner, Owner::Main(_));
    let of_main = graph.owners().filter(|(_, owner)| is_of_main(*owner));
    let mut pending: Vec<&str> = of_main.map(|(path, _)| path).collect();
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
    let all = in_all(graph, roots);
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

/// Checks that the `go.mod` file of the main module needs no change for
/// the packages that `graph` found for the packages of the command
/// line, `roots`: Go's `updatePrunedRoots`. Every module that a package
/// of `all` or of the command line is in is one the file requires, and
/// no `go.mod` file that was read asks for a higher version of a
/// module than the file does.
pub fn check_requirements<F: Files>(
    session: &mut Session<'_, F>,
    found: &Graph,
    roots: &[Box<str>],
) -> Step<()> {
    let spot = checked(session, found, roots)?;
    let modules = graph_if_read(session);
    if modules.is_none() {
        // Go checks the `go.mod` files of the modules that packages
        // came from, and reads the graph where one asks for more than
        // the main module does. The graph then selects that version,
        // which is not the one of the main module's `go.mod`.
        for release in &spot {
            if !passes_spot_check(session, release)? {
                return Err(NeedsGo::Stops);
            }
        }
    }
    // Without the graph, a version is higher than a requirement only
    // where the file requires one module twice.
    let module = session.main()?;
    let main = &module.path;
    let of_go = module.go_roots();
    let roots = module.roots.iter().map(|root| &root.release);
    for root in roots.chain(&of_go).filter(|root| root.path != *main) {
        let selected = match &modules {
            Some(modules) => modules.selected(&root.path),
            None => session.modules.root_version(&root.path),
        };
        if selected != Some(&*root.version) {
            return Err(NeedsGo::Stops);
        }
    }
    if found.has_stray() {
        // The graph is read for its files alone. One that does not
        // match `go.sum` stops the `go` command, and it downloads one
        // that is missing. Any other trouble with it goes unsaid.
        graph(session)?;
    }
    Ok(())
}
