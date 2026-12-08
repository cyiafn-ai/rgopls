//! The four methods every session has: `initialize`, `initialized`,
//! `shutdown` and `exit`. gopls's `internal/server/general.go`.

use std::io::Write;

use jsonrpc::{Job, Reply, ResponseError};

use super::capabilities;
use super::client::{Level, Refusal};
use super::server::{Options, Server, State};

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

/// `initialize`: the server says what it can do.
pub fn initialize<W: Write>(server: &mut Server<W>) -> Reply {
    if server.state >= State::Initializing {
        return Err(out_of_turn("initialize", server.state));
    }
    server.state = State::Initializing;
    server.options = Options::BARE;
    Ok(capabilities::result())
}

/// `initialized`: the server registers with the editor for what it lets
/// the server register for. It returns nothing if the connection ended
/// meanwhile.
pub fn initialized<W: Write>(server: &mut Server<W>, job: &Job) -> Option<Reply> {
    if server.state >= State::Initialized {
        return Some(Err(out_of_turn("initialized", server.state)));
    }
    server.state = State::Initialized;
    let (link, options) = (&server.link, server.options);
    if options.dynamic_watched_files {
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
    if options.dynamic_configuration {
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
