//! The error of a load as the user sees it while files are open:
//! gopls's `updateCriticalErrorStatus`. It is work that starts with
//! the first error and ends when a diagnosis finds none, and an
//! editor that shows progress keeps it in its status bar meanwhile.

use std::io::Write;
use std::mem;
use std::time::Duration;

use super::client::Level;
use super::options::Ability;
use super::progress::{Asked, DONE, Started, Work};
use super::server::Server;
use super::view::View;

/// What the work is called.
const TITLE: &str = "Error loading workspace";

/// What the user is shown of the error of a load.
#[derive(Debug, Default)]
pub enum Status {
    /// Nothing: no diagnosis found an error since the last one that
    /// found none.
    #[default]
    Clear,
    /// The editor was asked for a token to show the error under, on
    /// behalf of the view with the number `view` after the change
    /// with the number `change`, and has not answered.
    Asked {
        /// The question.
        asked: Asked,
        /// Who asked.
        view: u32,
        change: u64,
    },
    /// The error is shown as this work.
    Shown(Work),
}

impl Status {
    /// The token of the work, once the editor has made it.
    pub fn token(&self) -> Option<&str> {
        match self {
            Self::Shown(work) => work.token(),
            Self::Clear | Self::Asked { .. } => None,
        }
    }
}

/// Takes in the answer of the editor to the question for a token, if
/// there is one within `time`, and returns who asked. Nothing is
/// returned while the status waits for an answer or when no question
/// is open.
fn answered<W: Write>(server: &mut Server<W>, time: Duration) -> Option<(u32, u64)> {
    let (asked, view, change) = match mem::take(&mut server.status) {
        Status::Asked {
            asked,
            view,
            change,
        } => (asked, view, change),
        other @ (Status::Clear | Status::Shown(_)) => {
            server.status = other;
            return None;
        }
    };
    let started = asked.settle(&server.link, time);
    if let Some(Started::Asked(asked)) = started {
        server.status = Status::Asked {
            asked,
            view,
            change,
        };
        return None;
    }
    // Nothing more is said to an editor that is gone.
    let work = match started {
        Some(Started::Now(work)) => work,
        Some(Started::Asked(_)) | None => Work::Unsaid,
    };
    server.status = Status::Shown(work);
    Some((view, change))
}

/// Looks whether the editor has made the token it was asked for, and
/// starts the work if so. A diagnosis that was given up meanwhile
/// would not look.
pub fn poll<W: Write>(server: &mut Server<W>) {
    answered(server, Duration::ZERO);
}

/// Waits until the editor has answered the question for a token, if
/// one is open, and starts the work: the diagnosis that asked holds on
/// to its view until then, and gopls waits for it when the session
/// ends. An editor that is gone has answered.
pub fn settle<W: Write>(server: &mut Server<W>) {
    answered(server, Duration::MAX);
}

/// Tells the user of `error`, why the view at `place` has no
/// packages, or that it has none, after the diagnosis that followed
/// the change with the number `change`. The first error is logged and
/// starts the work, a later one is its news, and no error ends it.
///
/// It returns whether that is done. While an editor that shows
/// progress has not made the token for the work, it is not: gopls
/// waits there, and so must who diagnoses, by calling again.
pub fn update<W: Write>(
    server: &mut Server<W>,
    place: usize,
    change: u64,
    error: Option<&str>,
) -> bool {
    let Some(id) = server.views.get(place).map(|view| view.id) else {
        return true;
    };
    let me = (id, change);
    if matches!(server.status, Status::Asked { .. }) {
        match answered(server, Duration::ZERO) {
            None => return false,
            // The work has started with the error of who asked.
            Some(asker) if asker == me => return true,
            Some(_) => {}
        }
    }
    // The status bar of an editor has one line.
    let message = error.map(|error| error.replace('\n', " "));
    match (mem::take(&mut server.status), message) {
        (Status::Clear, None) => true,
        (Status::Clear, Some(message)) => {
            let labels = server.views.get(place).map(View::labels);
            let (error, labels) = (error.unwrap_or_default(), labels.unwrap_or_default());
            let text = format!("errors loading workspace: {error}{labels}");
            server.link.log(Level::Error, &text);
            let reports = server.options.can(Ability::WorkDoneProgress);
            let (view, _) = me;
            match Work::begin(&server.link, reports, TITLE, &message) {
                Some(Started::Now(work)) => server.status = Status::Shown(work),
                Some(Started::Asked(asked)) => {
                    server.status = Status::Asked {
                        asked,
                        view,
                        change,
                    };
                    return false;
                }
                None => server.status = Status::Shown(Work::Unsaid),
            }
            true
        }
        (Status::Shown(work), None) => {
            work.end(&server.link, DONE);
            true
        }
        (Status::Shown(work), Some(message)) => {
            work.report(&server.link, &message);
            server.status = Status::Shown(work);
            true
        }
        // A question without an answer was waited for above.
        (asked @ Status::Asked { .. }, _) => {
            server.status = asked;
            false
        }
    }
}
