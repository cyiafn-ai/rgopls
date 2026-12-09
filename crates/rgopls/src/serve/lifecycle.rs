//! The four methods every session has: `initialize`, `initialized`,
//! `shutdown` and `exit`. gopls's `internal/server/general.go`.

use std::io::Write;
use std::sync::Arc;
use std::{mem, thread};

use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::Value;

use super::client::{Level, Refusal};
use super::folders::Folder;
use super::options::{Ability, Options};
use super::progress::{DONE, Work};
use super::server::{Server, State};
use super::{capabilities, folders, status, view};

/// The id of the one session a server over the standard streams has.
pub const SESSION: &str = "1";

/// The registration for changes to the settings.
const CONFIGURATION: &str = concat!(
    r#"{"registrations":[{"id":"workspace/didChangeConfiguration","#,
    r#""method":"workspace/didChangeConfiguration"}]}"#,
);

/// The title and the first news of the work `initialized` ends with:
/// gopls looks whether it is time to ask the user about telemetry.
const PROMPT: (&str, &str) = (
    "Checking telemetry prompt",
    "Checking if gopls should prompt about telemetry...",
);

/// The error for `method` when the server is already in `state` or past
/// it.
fn out_of_turn(method: &str, state: State) -> ResponseError<'static> {
    let detail = format!("{method} called while server in {state} state");
    ResponseError::invalid_request(&detail)
}

/// The settings an editor sent with `params`, those of its `initialize`,
/// as JSON text. Nothing when it sent none, or `null`.
fn wishes<'a>(params: Option<Value<'_, 'a>>) -> Option<&'a [u8]> {
    params?.field("initializationOptions")?.raw()
}

/// The folders an editor named with `params`, those of its
/// `initialize`: its `workspaceFolders`, or else its `rootUri`, which
/// is named after the last part of its path.
fn pending(params: Option<Value<'_, '_>>) -> Vec<Folder> {
    let field = |name| params?.field(name);
    let mut folders = folders::listed(field("workspaceFolders"));
    let root = field("rootUri").map_or("", Value::text).to_owned();
    if folders.is_empty() && !root.is_empty() {
        // The decoder has read the URI as that of a file.
        let path = protocol::path_of(&root).unwrap_or_default();
        let name = protocol::base(&path).to_owned();
        folders.push(Folder { uri: root, name });
    }
    folders
}

/// `initialize`: the editor says with `params` what it can do and what
/// its user has set, and the server answers what it can do for them.
/// What it refuses of the settings waits for `initialized`.
pub fn initialize<W: Write>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    if server.state >= State::Initializing {
        return Err(out_of_turn("initialize", server.state));
    }
    server.state = State::Initializing;
    if let Some(wishes) = wishes(params) {
        server.configure(wishes);
    }
    server.options = Options::of(params);
    let name = params.and_then(|params| params.at(&["clientInfo", "name"]));
    server.client = name.map_or("", Value::text).into();
    server.pending = pending(params);
    let (options, settings) = (server.options, &server.settings);
    Ok(capabilities::result(params, options, settings))
}

/// Registers for changes to the settings, on behalf of the request
/// `job`, and returns its answer: a refusal is one. It returns nothing
/// if the connection ended meanwhile.
fn listen<W: Write>(server: &Server<W>, job: &Job) -> Option<Reply> {
    let options = server.options;
    // gopls registers for changes to the settings only with an editor
    // that it can also ask for them.
    if options.can(Ability::Configuration) && options.can(Ability::DynamicConfiguration) {
        match server
            .link
            .ask(job, "client/registerCapability", CONFIGURATION)
        {
            Ok(_) => {}
            Err(Refusal::Gone) => return None,
            Err(refusal) => return Some(Err(refusal.into_error())),
        }
    }
    Some(Ok(String::new()))
}

/// Tells of the look at the telemetry prompt, if the settings ask to
/// hear of all work, from a thread of its own as gopls does: the
/// request that started it is answered meanwhile, and the next ones do
/// not wait for the editor to make a token. Nothing is looked at here.
fn prompt<W: Write + Send + 'static>(server: &Server<W>) {
    if !server.verbose() {
        return;
    }
    let link = Arc::clone(&server.link);
    let reports = server.options.can(Ability::WorkDoneProgress);
    thread::spawn(move || {
        if let Some(work) = Work::start(&link, reports, PROMPT.0, PROMPT.1) {
            work.end(&link, DONE);
        }
    });
}

/// `initialized`: the server shows the user what it refused of the
/// settings, and registers with the editor for what it lets the server
/// register for. With the setting `verboseWorkDoneProgress` it tells
/// of the load of the workspace, which ends once the files are
/// watched, and of the look at the telemetry prompt after everything
/// else. It returns nothing if the connection ended meanwhile.
pub fn initialized<W>(server: &mut Server<W>, job: &Job) -> Option<Reply>
where
    W: Write + Send + 'static,
{
    if server.state >= State::Initialized {
        return Some(Err(out_of_turn("initialized", server.state)));
    }
    server.state = State::Initialized;
    for notice in mem::take(&mut server.notices) {
        server.link.show(Level::Error, &notice);
    }
    let pending = mem::take(&mut server.pending);
    folders::add(server, job, &pending)?;
    view::check_go_versions(server);
    let answer = listen(server, job)?;
    // gopls does not come to the prompt when the editor refused.
    if answer.is_ok() {
        prompt(server);
    }
    Some(answer)
}

/// `shutdown`: the session ends, and the server stays to hear `exit`.
/// It returns the result.
pub fn shutdown<W: Write>(server: &mut Server<W>) -> String {
    if server.state < State::Initialized {
        let text = "server shutdown without initialization";
        server.link.log(Level::Info, text);
    }
    if server.state != State::ShutDown {
        // gopls waits for a diagnosis that waits for the editor.
        status::settle(server);
        let text = format!("Shutdown session\n\tshutdown_session={SESSION}");
        server.link.log(Level::Info, &text);
        server.state = State::ShutDown;
        server.session.forget();
        server.views.clear();
        // The diagnosis of views that are gone is given up.
        if let Some(round) = server.round.take() {
            round.end(&server.link);
        }
        server.fresh.clear();
        server.undiagnosed.clear();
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
