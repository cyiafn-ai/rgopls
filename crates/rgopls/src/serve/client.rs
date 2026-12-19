//! The editor, as the server reaches it: log messages, messages for
//! the user, and calls that the request being handled can give up.

use std::io::Write;
use std::time::{Duration, SystemTime};

use jsonrpc::{CallError, Conn, Job, Pending, Queue, ResponseError};

use super::mcp::Errands;
use super::stamp::stamp;

/// How long a request that waits for the editor's answer goes without
/// looking whether it was cancelled.
const LOOK: Duration = Duration::from_millis(2);

/// The connection to the editor, with the requests that came over it.
#[derive(Debug)]
pub struct Link<W> {
    /// The connection.
    pub conn: Conn<W>,
    /// The requests that have arrived and are not answered yet.
    pub queue: Queue,
    /// The clock that log messages are stamped by.
    pub now: fn() -> SystemTime,
    /// What MCP left for the thread that answers, by the tickets of
    /// the requests that carry it.
    pub errands: Errands<W>,
}

/// The type of a `window/logMessage` or `window/showMessage`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// What gopls logs with `event.Error`, and what it shows the user
    /// about settings it refused.
    Error,
    /// What it logs with `event.Log` under a label `level` of 2.
    Warning,
    /// What it logs with `event.Log`, and what it shows the user when
    /// work is over that the editor shows no progress of.
    Info,
    /// What it shows the user when such work starts.
    Log,
}

impl Level {
    /// The number of the type, as JSON text.
    const fn number(self) -> &'static str {
        match self {
            Self::Error => "1",
            Self::Warning => "2",
            Self::Info => "3",
            Self::Log => "4",
        }
    }
}

/// Why a call to the editor has no result.
#[derive(Debug)]
pub enum Refusal {
    /// The request that made the call was cancelled. The error of Go's
    /// cancelled context.
    Cancelled,
    /// The connection ended, so nothing can be said to the editor any
    /// more.
    Gone,
    /// The editor answered with this error.
    Refused(Box<ResponseError<'static>>),
}

impl Refusal {
    /// The error that a request which gives up for this reason is
    /// answered with: the editor's own, or that of Go's context.
    #[must_use]
    pub fn into_error(self) -> ResponseError<'static> {
        match self {
            Self::Refused(error) => *error,
            Self::Cancelled | Self::Gone => ResponseError::new(0, "context canceled"),
        }
    }
}

impl<W: Write> Link<W> {
    /// Sends a `window/logMessage` with `text` behind the time, as
    /// gopls's `protocol.LogEvent` does. gopls sends it from a thread of
    /// its own, so the message can come after the answer it belongs to;
    /// here it comes before.
    pub fn log(&self, level: Level, text: &str) {
        let message = format!("{}{text}\n", stamp((self.now)()));
        self.tell("window/logMessage", level, &message);
    }

    /// Sends a `window/showMessage`, which the editor shows the user:
    /// `text` as it is.
    pub fn show(&self, level: Level, text: &str) {
        self.tell("window/showMessage", level, text);
    }

    /// Sends `message` with its type as the notification `method`.
    fn tell(&self, method: &str, level: Level, message: &str) {
        let sent = self.conn.notify(method, |out| {
            out.push_str("{\"type\":");
            out.push_str(level.number());
            out.push_str(",\"message\":");
            json::write_str(out, message);
            out.push('}');
        });
        // gopls does not look at whether a message was written.
        drop(sent);
    }

    /// Calls `method` of the editor with the JSON text `params`, on
    /// behalf of the request `job`, and waits for the result, as gopls's
    /// `protocol.Call` does.
    ///
    /// # Errors
    ///
    /// Returns the editor's error, and [`Refusal::Cancelled`] when `job`
    /// is cancelled first. The editor is then told to cancel the call. A
    /// call that is cancelled before it starts is not sent, and is
    /// cancelled by its id all the same.
    pub fn ask(&self, job: &Job, method: &str, params: &str) -> Result<Vec<u8>, Refusal> {
        self.ask_while(job, method, params, || ())
    }

    /// The same, and `meanwhile` is called again and again while the
    /// answer has not come: for what gopls does beside the request.
    ///
    /// # Errors
    ///
    /// Those of [`Link::ask`].
    pub fn ask_while<F: FnMut()>(
        &self,
        job: &Job,
        method: &str,
        params: &str,
        meanwhile: F,
    ) -> Result<Vec<u8>, Refusal> {
        if job.is_cancelled() {
            self.cancel(self.conn.skip());
            return Err(Refusal::Cancelled);
        }
        let Ok(pending) = self.conn.begin(method, |out| out.push_str(params)) else {
            return Err(Refusal::Gone);
        };
        self.answer_of(&pending, Some(job), meanwhile)
    }

    /// Calls `method` of the editor with the JSON text `params` and
    /// waits for the result whatever becomes of the request it is made
    /// for, as gopls does with a context that nothing cancels.
    ///
    /// # Errors
    ///
    /// Returns the editor's error, and [`Refusal::Gone`] when the
    /// connection ends first.
    pub fn ask_detached(&self, method: &str, params: &str) -> Result<Vec<u8>, Refusal> {
        let Ok(pending) = self.conn.begin(method, |out| out.push_str(params)) else {
            return Err(Refusal::Gone);
        };
        self.answer_of(&pending, None, || {})
    }

    /// Waits for the editor's answer to `pending`, calling `meanwhile`
    /// every [`LOOK`], and gives the call up when `job` is cancelled.
    fn answer_of<F: FnMut()>(
        &self,
        pending: &Pending,
        job: Option<&Job>,
        mut meanwhile: F,
    ) -> Result<Vec<u8>, Refusal> {
        let cancelled = || job.is_some_and(Job::is_cancelled);
        loop {
            let outcome = pending.wait_for(LOOK);
            if cancelled() {
                self.cancel(pending.id());
            }
            return match outcome {
                Some(Ok(result)) => Ok(result),
                Some(Err(CallError::Refused(error))) => Err(Refusal::Refused(error)),
                Some(Err(CallError::Closed | CallError::Send(_))) => Err(Refusal::Gone),
                None if cancelled() => Err(Refusal::Cancelled),
                None => {
                    meanwhile();
                    continue;
                }
            };
        }
    }

    /// Tells the editor to cancel the call `id`.
    fn cancel(&self, id: i64) {
        let sent = self.conn.notify("$/cancelRequest", |out| {
            out.push_str("{\"id\":");
            json::write_int(out, id);
            out.push('}');
        });
        // gopls does not look at whether the notification was written.
        drop(sent);
    }
}
