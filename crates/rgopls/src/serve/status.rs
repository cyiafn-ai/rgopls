//! The error of a load as the user sees it while files are open:
//! gopls's `updateCriticalErrorStatus`. It is work that starts with
//! the first error and ends when a diagnosis finds none, and an
//! editor that shows progress keeps it in its status bar meanwhile.

use std::io::Write;
use std::mem;
use std::time::{Duration, Instant};

use super::client::Level;
use super::options::Ability;
use super::progress::{Asked, DONE, Started, Work};
use super::server::Server;
use super::view::View;

/// What the work is called.
const TITLE: &str = "Error loading workspace";

/// Who asked the editor for the token: the number of a view and the
/// number of the change it was diagnosed after.
type Asker = (u32, u64);

/// What the user is shown of the error of a load.
#[derive(Debug, Default)]
pub enum Status {
    /// Nothing: no diagnosis found an error since the last one that
    /// found none.
    #[default]
    Clear,
    /// The editor was asked for a token to show the error under, on
    /// behalf of `by`, and has not answered.
    Asked {
        /// The question.
        asked: Asked,
        by: Asker,
    },
    /// The error is shown as this work. `by` asked for its token and
    /// has yet to hear that the work started with its error.
    Shown { work: Work, by: Option<Asker> },
}

impl Status {
    /// The token of the work, once the editor has made it.
    pub fn token(&self) -> Option<&str> {
        match self {
            Self::Shown { work, .. } => work.token(),
            Self::Clear | Self::Asked { .. } => None,
        }
    }
}

/// When the editor is next looked at for a token it was asked for and
/// has not made: after 2 ms at first, and then after twice the time,
/// six times over.
#[derive(Debug)]
pub struct Looks {
    /// How often in a row the editor was found without an answer.
    missed: u32,
    at: Instant,
}

/// How long the first look waits, and how often that doubles.
const LOOK: Duration = Duration::from_millis(2);
const DOUBLINGS: u32 = 6;

impl Default for Looks {
    fn default() -> Self {
        Self {
            missed: 0,
            at: Instant::now(),
        }
    }
}

impl Looks {
    /// When to look next.
    pub const fn at(&self) -> Instant {
        self.at
    }

    /// Takes note of a look: whether it `found` the editor's answer.
    pub fn looked(&mut self, found: bool) {
        self.missed = if found { 0 } else { self.missed + 1 };
        self.at = Instant::now() + LOOK * (1 << self.missed.min(DOUBLINGS));
    }
}

/// Takes in the answer of the editor to the question for a token, if
/// there is one within `time`, and returns whether there was. There
/// is none while the status waits for an answer and when no question
/// is open.
fn answered<W: Write>(server: &mut Server<W>, time: Duration) -> bool {
    let (asked, by) = match mem::take(&mut server.status) {
        Status::Asked { asked, by } => (asked, by),
        other @ (Status::Clear | Status::Shown { .. }) => {
            server.status = other;
            return false;
        }
    };
    let started = asked.settle(&server.link, time);
    if let Some(Started::Asked(asked)) = started {
        server.status = Status::Asked { asked, by };
        return false;
    }
    // Nothing more is said to an editor that is gone.
    let work = match started {
        Some(Started::Now(work)) => work,
        Some(Started::Asked(_)) | None => Work::Unsaid,
    };
    server.status = Status::Shown { work, by: Some(by) };
    true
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
    if matches!(server.status, Status::Asked { .. }) && !answered(server, Duration::ZERO) {
        return false;
    }
    // The work has started with the error of who asked, whoever saw
    // the answer of the editor first.
    if let Status::Shown { by, .. } = &mut server.status
        && *by == Some(me)
    {
        *by = None;
        return true;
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
            match Work::begin(&server.link, reports, TITLE, &message) {
                Some(Started::Now(work)) => server.status = Status::Shown { work, by: None },
                Some(Started::Asked(asked)) => {
                    server.status = Status::Asked { asked, by: me };
                    return false;
                }
                None => {
                    let work = Work::Unsaid;
                    server.status = Status::Shown { work, by: None };
                }
            }
            true
        }
        (Status::Shown { work, .. }, None) => {
            work.end(&server.link, DONE);
            true
        }
        (Status::Shown { work, by }, Some(message)) => {
            work.report(&server.link, &message);
            server.status = Status::Shown { work, by };
            true
        }
        // A question without an answer was waited for above.
        (asked @ Status::Asked { .. }, _) => {
            server.status = asked;
            false
        }
    }
}
