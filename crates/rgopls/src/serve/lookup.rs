//! The view that answers for a file: gopls's `Session.SnapshotOf` and
//! `Session.FileOf`.

use std::io::Write;

use jsonrpc::ResponseError;

use super::changed;
use super::diagnose;
use super::round;
use super::server::{Server, State};
use super::view::View;
use crate::metadata::of_arguments;

/// Whether `view` has loaded a package that says what the file `uri`
/// is part of: one the `go` command did not make for the file because
/// the file was named, unless the file is a program of its own. The
/// file of the package `builtin` has no package and counts too.
fn holds(view: &View, uri: &str) -> bool {
    let mut of_file = view.packages.graph.for_file(uri);
    view.packages.builtin.as_deref() == Some(uri)
        || of_file.any(|package| !of_arguments(package.id.as_str()) || package.standalone)
}

/// The view gopls takes for the one of the file `uri`, a clean URI,
/// by its place: the best view of the file, or else the first view
/// that loaded a package of it, or else the first view. gopls's
/// `SnapshotOf`. Nothing is returned when there is no view.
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
    // gopls waits for each view to load, in order, and stops at the
    // first that has the file: the views after it are not asked.
    for place in 0..server.views.len() {
        diagnose::await_loaded(server, place);
        if server.views.get(place).is_some_and(|view| holds(view, uri)) {
            return Some(place);
        }
    }
    (!server.views.is_empty()).then_some(0)
}

/// The view that answers a question about the file `uri`, by its
/// place: gopls's `FileOf`. The view knows the file from then on,
/// under the URI as it is written, whether the file is there or not.
///
/// # Errors
///
/// gopls's words for a session that is over and for one without a
/// view, with code 0.
pub fn file_of<W: Write + Send>(
    server: &mut Server<W>,
    uri: &str,
) -> Result<usize, ResponseError<'static>> {
    if server.state == State::ShutDown {
        return Err(ResponseError::new(0, "session is shut down".to_owned()));
    }
    // The decoder has read the URI as that of a file.
    let place = protocol::cleaned(uri).unwrap_or_default();
    let Some(at) = view_of(server, &place) else {
        return Err(ResponseError::new(0, "no views".to_owned()));
    };
    if let Some(view) = server.views.get_mut(at) {
        view.read.insert(uri.into());
    }
    Ok(at)
}

/// The view that answers a request about the file `uri`: [`file_of`]
/// once the diagnosis has made the steps that are due by now. gopls
/// diagnoses beside its requests, from the moment a change is taken
/// in, so it has looked at the changed files when a request comes
/// that an editor sent after the answer to the change.
///
/// # Errors
///
/// Those of [`file_of`].
pub fn asked<W: Write + Send>(
    server: &mut Server<W>,
    uri: &str,
) -> Result<usize, ResponseError<'static>> {
    round::step_due(server);
    file_of(server, uri)
}
