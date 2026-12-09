//! The open files that no view has a package for: gopls's
//! `MetadataForFile`, for views whose packages the `go` command does
//! not list, and its `OrphanedFileDiagnostics`.

use std::io::Write;

use super::changed;
use super::client::Level;
use super::diagnose;
use super::diagnostics::{Diagnostic, LIST, Report, WARNING};
use super::loading;
use super::server::Server;
use super::session::Overlay;
use crate::kind::Kind;
use crate::views::{self, ViewType};

/// Asks the `go` command for the package of the file `uri` on behalf
/// of the view at `place`, unless it was asked in vain since the file
/// last changed what it says of its package. gopls's
/// `MetadataForFile`, which finds no package either way here.
pub fn seek<W: Write + Send>(server: &mut Server<W>, place: usize, uri: &str) {
    let adhoc = |server: &Server<W>| {
        let view = server.views.get(place);
        view.is_some_and(|view| view.definition.kind == ViewType::AdHoc)
    };
    // A view of one directory has the file if it has any package.
    if adhoc(server) {
        diagnose::await_loaded(server, place);
    }
    let known = |server: &Server<W>| {
        let view = server.views.get(place);
        view.is_none_or(|view| view.unloadable.contains(uri))
    };
    if known(server) {
        return;
    }
    // gopls counts every load of its process to name it in the log,
    // also one that asks nothing.
    server.loads += 1;
    if let Some(view) = server.views.get(place) {
        loading::file(server, view, server.loads, uri);
    }
    if let Some(view) = server.views.get_mut(place) {
        view.unloadable.insert(uri.into());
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
/// for it: `message` at the name of its package, or nothing for a file
/// whose package clause names none.
fn orphan<W>(server: &Server<W>, uri: &str, message: String, report: &mut Report) {
    let open = server.session.overlay(uri);
    let Some(range) = open.and_then(Overlay::package_name) else {
        return;
    };
    let diagnostic = Diagnostic {
        range,
        severity: WARNING,
        source: LIST,
        message,
    };
    report.insert(uri.to_owned(), vec![diagnostic]);
}

/// What the view at `place` says of the open files `uris`, which it
/// is the view of: gopls's `Snapshot.orphanedFileDiagnostics`. It
/// asks the `go` command about each Go file among them once more if
/// the file may have a package now.
fn of_view<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    uris: &[Box<str>],
    report: &mut Report,
) {
    diagnose::await_loaded(server, place);
    for uri in uris {
        if views::kind_of(&server.session, uri) != Some(Kind::Go) {
            continue;
        }
        seek(server, place, uri);
        let Some(view) = server.views.get(place) else {
            return;
        };
        let Some(failure) = &view.failure else {
            // gopls then looks for the module of the file and says
            // how to add it to the workspace.
            let text = "rgopls: files without a package in a view that loaded are not built yet";
            server.link.log(Level::Error, text);
            continue;
        };
        let message = format!("initialization failed: {}", failure.main);
        orphan(server, uri, message, report);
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
                orphan(server, &uri, message, &mut report);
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
