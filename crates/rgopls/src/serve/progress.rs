//! Work that the server tells the editor about while it goes on.
//! gopls's `internal/progress`.

use std::hash::{BuildHasher as _, Hasher as _, RandomState};
use std::io::Write;

use jsonrpc::{CallError, ResponseError};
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

/// A token that no work has yet: a number below 2^63 in decimal, as
/// gopls makes them.
fn token() -> String {
    let random = RandomState::new().build_hasher().finish();
    (random >> 1).to_string()
}

/// Reports under `token` that work has come to the stage `kind`, with
/// the `members` that the stage has, each a name and a text.
fn report<W: Write>(link: &Link<W>, token: &str, kind: &str, members: &[(&str, &str)]) {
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
        out.push_str("}}");
    });
    // gopls logs a report that was not written, for nobody to read.
    drop(sent);
}

impl Work {
    /// Tells the editor at the other end of `link` that the work
    /// `title` starts, with `message` as its first news. An editor that
    /// `reports` progress is asked to make a token first, and the
    /// answer is waited for whatever becomes of the request that the
    /// work belongs to. If it refuses, that is logged and nothing more
    /// is said of the work. Any other editor is shown `message`.
    ///
    /// It returns nothing when the connection ended meanwhile.
    pub fn start<W: Write>(
        link: &Link<W>,
        reports: bool,
        title: &str,
        message: &str,
    ) -> Option<Self> {
        if !reports {
            link.show(Level::Log, message);
            return Some(Self::Shown);
        }
        let token = token();
        let made = link.conn.call("window/workDoneProgress/create", |out| {
            out.push_str("{\"token\":\"");
            out.push_str(&token);
            out.push_str("\"}");
        });
        match made {
            Ok(_) => {}
            Err(CallError::Refused(error)) => {
                let text = format!("starting work for {title}: {}", error.message);
                link.log(Level::Error, &text);
                return Some(Self::Unsaid);
            }
            Err(CallError::Closed | CallError::Send(_)) => return None,
        }
        report(
            link,
            &token,
            "begin",
            &[("title", title), ("message", message)],
        );
        Some(Self::Reported(token))
    }

    /// Tells the editor at the other end of `link` that the work is
    /// over, with `message` as its last news.
    pub fn end<W: Write>(self, link: &Link<W>, message: &str) {
        match self {
            Self::Unsaid => {}
            Self::Shown => link.show(Level::Info, message),
            Self::Reported(token) => report(link, &token, "end", &[("message", message)]),
        }
    }
}

/// The answer to a `window/workDoneProgress/cancel` with `params`. No
/// work here can be cancelled, and none goes on while a request is
/// handled, so the token is one the server does not know. gopls shows
/// it as Go's `%q` does, which fits a string alone.
#[must_use]
pub fn cancel(params: Option<Value<'_, '_>>) -> ResponseError<'static> {
    let token = params
        .and_then(|params| params.field("token"))
        .and_then(Value::raw)
        .and_then(|raw| json::parse(raw).ok());
    let shown = gofmt::format(Verb::Quoted, token.as_ref());
    ResponseError::new(0, format!("token {shown} not found in progress"))
}
