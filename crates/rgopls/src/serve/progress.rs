//! Work that the server tells the editor about while it goes on.
//! gopls's `internal/progress`.

use std::hash::{BuildHasher as _, Hasher as _, RandomState};
use std::io::Write;

use std::time::Duration;

use jsonrpc::{CallError, Pending, ResponseError};
use lsptypes::Value;
use lsptypes::gofmt::{self, Verb};

use super::client::{Level, Link};

/// What gopls says at the end of all the work it tells about so far.
pub const DONE: &str = "Done.";

/// A piece of work that has started, by how the editor hears of it.
#[derive(Debug, PartialEq, Eq)]
pub enum Work {
    /// Not at all: the settings do not ask for it, or the editor
    /// refused to make a token.
    Unsaid,
    /// By a message for the user at the start and one at the end,
    /// because the editor shows no progress.
    Shown,
    /// By what is reported under this token, which the editor made
    /// when it was asked to.
    Reported(String),
}

/// How long one wait for an editor's token is, where the wait goes on
/// until there is an answer.
const PATIENCE: Duration = Duration::from_secs(3600);

/// A token that no work has yet: a number below 2^63 in decimal, as
/// gopls makes them.
fn token() -> String {
    let random = RandomState::new().build_hasher().finish();
    (random >> 1).to_string()
}

/// Reports under `token` that work has come to the stage `kind`, with
/// the `members` that the stage has, each a name and a text, and how
/// much of the work is `done` in hundredths if the stage says so.
fn report<W: Write>(
    link: &Link<W>,
    token: &str,
    kind: &str,
    members: &[(&str, &str)],
    done: Option<u32>,
) {
    let sent = link.conn.notify("$/progress", |out| {
        out.push_str("{\"token\":\"");
        out.push_str(token);
        out.push_str("\",\"value\":{\"kind\":\"");
        out.push_str(kind);
        out.push('"');
        for (name, text) in members {
            out.push_str(",\"");
            out.push_str(name);
            out.push_str("\":");
            json::write_str(out, text);
        }
        if let Some(done) = done {
            out.push_str(",\"percentage\":");
            out.push_str(&done.to_string());
        }
        out.push_str("}}");
    });
    // gopls logs a report that was not written, for nobody to read.
    drop(sent);
}

/// Work whose token the editor was asked to make and has not made
/// yet.
#[derive(Debug)]
pub struct Asked {
    /// The token.
    token: String,
    /// The call that asks for it.
    made: Pending,
    /// What the work is called, and its first news.
    title: Box<str>,
    message: Box<str>,
}

/// How work starts: at once, or once the editor has made a token.
#[derive(Debug)]
pub enum Started {
    /// The work has started.
    Now(Work),
    /// The editor was asked for a token.
    Asked(Asked),
}

impl Asked {
    /// Starts the work if the editor answers within `time`, and
    /// gives the question back if it does not. An editor that refuses
    /// the token is logged, and nothing more is said of the work.
    /// Nothing is returned when the connection ended meanwhile.
    pub fn settle<W: Write>(self, link: &Link<W>, time: Duration) -> Option<Started> {
        match self.made.wait_for(time) {
            None => Some(Started::Asked(self)),
            Some(Ok(_)) => {
                let members = [("title", &*self.title), ("message", &*self.message)];
                report(link, &self.token, "begin", &members, None);
                Some(Started::Now(Work::Reported(self.token)))
            }
            Some(Err(CallError::Refused(error))) => {
                let text = format!("starting work for {}: {}", self.title, error.message);
                link.log(Level::Error, &text);
                Some(Started::Now(Work::Unsaid))
            }
            Some(Err(CallError::Closed | CallError::Send(_))) => None,
        }
    }
}

impl Work {
    /// Tells the editor at the other end of `link` that the work
    /// `title` starts, with `message` as its first news. An editor that
    /// `reports` progress is asked to make a token first, and the work
    /// starts when it has. Any other editor is shown `message`.
    ///
    /// It returns nothing when the connection ended meanwhile.
    pub fn begin<W: Write>(
        link: &Link<W>,
        reports: bool,
        title: &str,
        message: &str,
    ) -> Option<Started> {
        if !reports {
            link.show(Level::Log, message);
            return Some(Started::Now(Self::Shown));
        }
        let token = token();
        let made = link.conn.begin("window/workDoneProgress/create", |out| {
            out.push_str("{\"token\":\"");
            out.push_str(&token);
            out.push_str("\"}");
        });
        Some(Started::Asked(Asked {
            token,
            made: made.ok()?,
            title: title.into(),
            message: message.into(),
        }))
    }

    /// The same, and the answer of an editor that is asked for a
    /// token is waited for whatever becomes of the request that the
    /// work belongs to.
    pub fn start<W: Write>(
        link: &Link<W>,
        reports: bool,
        title: &str,
        message: &str,
    ) -> Option<Self> {
        let mut started = Self::begin(link, reports, title, message)?;
        loop {
            match started {
                Started::Now(work) => return Some(work),
                Started::Asked(asked) => started = asked.settle(link, PATIENCE)?,
            }
        }
    }

    /// The token the editor hears of the work under, if it made one.
    pub fn token(&self) -> Option<&str> {
        match self {
            Self::Reported(token) => Some(token),
            Self::Unsaid | Self::Shown => None,
        }
    }

    /// Tells the editor at the other end of `link` the news `message`
    /// of the work, if it has a token for it: gopls's `Report`, which
    /// says nothing to an editor that shows no progress.
    pub fn report<W: Write>(&self, link: &Link<W>, message: &str) {
        if let Self::Reported(token) = self {
            let message = message.strip_suffix('\n').unwrap_or(message);
            // gopls knows no share of this work that is done.
            report(link, token, "report", &[("message", message)], Some(0));
        }
    }

    /// Tells the editor at the other end of `link` that the work is
    /// over, with `message` as its last news.
    pub fn end<W: Write>(self, link: &Link<W>, message: &str) {
        match self {
            Self::Unsaid => {}
            Self::Shown => link.show(Level::Info, message),
            Self::Reported(token) => report(link, &token, "end", &[("message", message)], None),
        }
    }
}

/// The answer to a `window/workDoneProgress/cancel` with `params`,
/// while the work with the tokens `live` goes on. No work here can be
/// cancelled, and gopls says so of work that goes on. Any other token
/// is one it does not know, and it shows that as Go's `%q` does,
/// which fits a string alone.
#[must_use]
pub fn cancel(params: Option<Value<'_, '_>>, live: &[Option<&str>]) -> ResponseError<'static> {
    let token = params
        .and_then(|params| params.field("token"))
        .and_then(Value::raw)
        .and_then(|raw| json::parse(raw).ok());
    let shown = gofmt::format(Verb::Quoted, token.as_ref());
    // The tokens gopls makes are strings, and a number is none of them.
    let named = token.as_ref().and_then(json::Value::as_str);
    if named.is_some_and(|named| live.contains(&Some(named))) {
        return ResponseError::new(0, format!("work {shown} is not cancellable"));
    }
    ResponseError::new(0, format!("token {shown} not found in progress"))
}
