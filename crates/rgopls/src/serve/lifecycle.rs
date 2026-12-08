//! The four methods every session has: `initialize`, `initialized`,
//! `shutdown` and `exit`. gopls's `internal/server/general.go`.

use std::io::Write;
use std::mem;

use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::Value;

use super::capabilities;
use super::client::{Level, Refusal};
use super::options::{Ability, Options};
use super::server::{Server, State};

/// The id of the one session a server over the standard streams has.
pub const SESSION: &str = "1";

/// The registration for changes to the files that every workspace
/// watches, also one without a folder.
const WATCH: &str = concat!(
    r#"{"registrations":[{"id":"workspace/didChangeWatchedFiles-0","#,
    r#""method":"workspace/didChangeWatchedFiles","#,
    r#""registerOptions":{"watchers":[{"globPattern":"**/*.{mod,work}","kind":7}]}}]}"#,
);

/// The registration for changes to the settings.
const CONFIGURATION: &str = concat!(
    r#"{"registrations":[{"id":"workspace/didChangeConfiguration","#,
    r#""method":"workspace/didChangeConfiguration"}]}"#,
);

/// The error for `method` when the server is already in `state` or past
/// it.
fn out_of_turn(method: &str, state: State) -> ResponseError<'static> {
    let detail = format!("{method} called while server in {state} state");
    ResponseError::invalid_request(&detail)
}

/// The settings an editor sent with `params`, those of its `initialize`.
/// Nothing when it sent none, or `null`.
fn wishes<'a>(params: Option<Value<'_, 'a>>) -> Option<json::Value<'a>> {
    let text = params?.field("initializationOptions")?.raw()?;
    // The decoder of the parameters has read the text as JSON already.
    json::parse(text).ok()
}

/// `initialize`: the editor says with `params` what it can do and what
/// its user has set, and the server answers what it can do for them.
/// What it refuses of the settings waits for `initialized`.
pub fn initialize<W: Write>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    if server.state >= State::Initializing {
        return Err(out_of_turn("initialize", server.state));
    }
    server.state = State::Initializing;
    let refused = wishes(params).and_then(|wishes| server.settings.set(&wishes));
    server.notices.extend(refused);
    server.options = Options::of(params);
    let (options, settings) = (server.options, &server.settings);
    Ok(capabilities::result(params, options, settings))
}

/// `initialized`: the server shows the user what it refused of the
/// settings, and registers with the editor for what it lets the server
/// register for. It returns nothing if the connection ended meanwhile.
pub fn initialized<W: Write>(server: &mut Server<W>, job: &Job) -> Option<Reply> {
    if server.state >= State::Initialized {
        return Some(Err(out_of_turn("initialized", server.state)));
    }
    server.state = State::Initialized;
    let (link, options) = (&server.link, server.options);
    for notice in mem::take(&mut server.notices) {
        link.show(Level::Error, &notice);
    }
    if options.can(Ability::DynamicWatchedFiles) {
        match link.ask(job, "client/registerCapability", WATCH) {
            // gopls does not log that a request was cancelled.
            Ok(_) | Err(Refusal::Cancelled) => {}
            Err(Refusal::Gone) => return None,
            Err(Refusal::Refused(error)) => {
                let message = &error.message;
                let text = format!("failed to register for file watching notifications: {message}");
                link.log(Level::Error, &text);
            }
        }
    }
    // gopls registers for changes to the settings only with an editor
    // that it can also ask for them.
    if options.can(Ability::Configuration) && options.can(Ability::DynamicConfiguration) {
        match link.ask(job, "client/registerCapability", CONFIGURATION) {
            Ok(_) => {}
            Err(Refusal::Gone) => return None,
            Err(refusal) => return Some(Err(refusal.into_error())),
        }
    }
    Some(Ok(String::new()))
}

/// `shutdown`: the session ends, and the server stays to hear `exit`.
/// It returns the result.
pub fn shutdown<W: Write>(server: &mut Server<W>) -> String {
    if server.state < State::Initialized {
        let text = "server shutdown without initialization";
        server.link.log(Level::Info, text);
    }
    if server.state != State::ShutDown {
        let text = format!("Shutdown session\n\tshutdown_session={SESSION}");
        server.link.log(Level::Info, &text);
        server.state = State::ShutDown;
    }
    String::new()
}

/// `exit`: the program ends, with success if the session was shut down
/// first. It has no answer, also when it is a call.
pub fn exit<W: Write>(server: &mut Server<W>) -> Option<Reply> {
    server.link.conn.close();
    server.left = Some(u8::from(server.state != State::ShutDown));
    None
}
