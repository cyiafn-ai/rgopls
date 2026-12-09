//! The open files that no view has a package for: gopls's
//! `MetadataForFile` and its `OrphanedFileDiagnostics`.

use std::io::Write;

use super::changed;
use super::client::Level;
use super::diagnose;
use super::diagnostics::{Diagnostic, LIST, Report, WARNING};
use super::loading;
use super::packages::{self, UNCHECKED};
use super::server::Server;
use super::session::Overlay;
use super::unowned::{self, Listed, Said};
use super::view::View;
use crate::kind::Kind;
use crate::metadata::of_arguments;
use crate::views::{self, ViewType};

/// Asks the `go` command for the package of the file `uri` on behalf
/// of the view at `place`, unless the view has a package of the file
/// or the command was asked in vain since the file last changed what
/// it says of its package. gopls's `MetadataForFile`.
pub fn seek<W: Write + Send>(server: &mut Server<W>, place: usize, uri: &str) {
    let adhoc = |server: &Server<W>| {
        let view = server.views.get(place);
        view.is_some_and(|view| view.definition.kind == ViewType::AdHoc)
    };
    // A view of one directory has the file if it has any package.
    if adhoc(server) {
        diagnose::await_loaded(server, place);
    }
    let has = |view: &View| view.packages.graph.for_file(uri).next().is_some();
    let known = |server: &Server<W>| {
        let view = server.views.get(place);
        view.is_none_or(|view| view.unloadable.contains(uri) || has(view))
    };
    if known(server) {
        return;
    }
    // gopls counts every load of its process to name it in the log,
    // also one that asks nothing.
    server.loads += 1;
    let Some(view) = server.views.get(place) else {
        return;
    };
    let landed = loading::file(server, view, server.loads, uri);
    if let Some(view) = server.views.get_mut(place) {
        packages::take(&server.session, view, landed);
        if !has(view) {
            view.unloadable.insert(uri.into());
        }
    }
}

/// The view gopls takes for the one of the file `uri`, a clean URI,
/// by its place: the best view of the file, and the first view for a
/// file that has none. gopls's `SnapshotOf`, for views without
/// packages. Nothing is returned when there is no view.
pub fn view_of<W: Write + Send>(server: &mut Server<W>, uri: &str) -> Option<usize> {
    if let Some(best) = changed::best(server, uri) {
        return Some(best);
    }
    if server.session.sought(uri).is_some_and(Option::is_some) {
        // The view gopls remembers for the file went when the
        // settings changed. gopls forgets it here, and looks for the
        // best view when it is next asked.
        server.session.lose(uri);
    }
    // gopls then looks for a view that has loaded the file, and waits
    // for each to load.
    for place in 0..server.views.len() {
        diagnose::await_loaded(server, place);
    }
    (!server.views.is_empty()).then_some(0)
}

/// What is said of the open file `uri` because no view has a package
/// for it: `message` at the name of its package, with `data` for the
/// fixes, or nothing for a file whose package clause names none.
fn orphan<W>(server: &Server<W>, uri: &str, (message, data): Said, report: &mut Report) {
    let open = server.session.overlay(uri);
    let Some(range) = open.and_then(Overlay::package_name) else {
        return;
    };
    let diagnostic = Diagnostic {
        range,
        severity: WARNING,
        source: LIST,
        message,
        data,
    };
    report.insert(uri.to_owned(), vec![diagnostic]);
}

/// Whether the open Go file `uri` has no package in the view at
/// `place` that says what is wrong with it: no package at all, or
/// only one the `go` command made for the file because the file was
/// named, unless the file is a program of its own. The command is
/// asked about the file once more if it may have a package now.
fn is_orphan<W: Write + Send>(server: &mut Server<W>, place: usize, uri: &str) -> bool {
    let builtin = |view: &View| view.packages.builtin.as_deref() == Some(uri);
    let go = views::kind_of(&server.session, uri) == Some(Kind::Go);
    if !go || server.views.get(place).is_none_or(builtin) {
        return false;
    }
    seek(server, place, uri);
    let Some(view) = server.views.get(place) else {
        return false;
    };
    let mut of_file = view.packages.graph.for_file(uri).peekable();
    let any = of_file.peek().is_some();
    if of_file.any(|package| !of_arguments(package.id.as_str()) || package.standalone) {
        return false;
    }
    if any {
        // gopls checks the types of the package made for the file,
        // and says what is wrong with the file.
        server.link.log(Level::Error, UNCHECKED);
    }
    true
}

/// What the view at `place` says of the open files `uris`, which it
/// is the view of: gopls's `Snapshot.orphanedFileDiagnostics`.
fn of_view<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    uris: &[Box<str>],
    report: &mut Report,
) {
    diagnose::await_loaded(server, place);
    let mut orphaned = Vec::new();
    for uri in uris {
        if is_orphan(server, place, uri) {
            orphaned.push(&**uri);
        }
    }
    let Some(view) = server.views.get(place).filter(|_| !orphaned.is_empty()) else {
        return;
    };
    let listed = view.failure.is_none().then(|| Listed::of(view));
    for uri in orphaned {
        let said = match (&view.failure, &listed) {
            (Some(failure), _) => {
                let message = format!("initialization failed: {}", failure.main);
                (message, String::new())
            }
            (None, Some(listed)) => unowned::said(server, view, listed, uri),
            (None, None) => continue,
        };
        orphan(server, uri, said, report);
    }
}

/// What is said of the open files that no view has a package for, by
/// their URIs: gopls's `Session.OrphanedFileDiagnostics`. Without a
/// view, every open Go file is such a file.
pub fn diagnose<W: Write + Send>(server: &mut Server<W>) -> Report {
    let mut report = Report::new();
    let mut by_view: Vec<Vec<Box<str>>> = vec![Vec::new(); server.views.len()];
    for (uri, place) in server.session.places() {
        match view_of(server, &place).and_then(|view| by_view.get_mut(view)) {
            Some(uris) => uris.push(uri),
            None if uri.ends_with(".go") => {
                // The decoder has read the URI as that of a file.
                let path = protocol::path_of(&uri).unwrap_or_default();
                let message = format!(
                    "No active builds contain {path}: consider opening a new workspace folder containing it"
                );
                orphan(server, &uri, (message, String::new()), &mut report);
            }
            None => {}
        }
    }
    for (place, uris) in by_view.iter().enumerate() {
        if !uris.is_empty() {
            of_view(server, place, uris, &mut report);
        }
    }
    report
}
