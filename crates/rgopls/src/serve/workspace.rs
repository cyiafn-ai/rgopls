//! `workspace/didChangeConfiguration`: the editor says that its
//! settings changed, and the server asks it for them. gopls's
//! `DidChangeConfiguration` and `fetchFolderOptions`.

use std::io::Write;

use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::{TypeId, Value};

use super::client::{Level, Refusal};
use super::options::Ability;
use super::progress::DONE;
use super::server::Server;

/// The method of gopls's client that asks. Its result is the type of
/// the answer: a list with the settings for each item asked for.
const ASKS: &str = "Client.Configuration";

/// The title and the first news of the work that follows a change:
/// gopls diagnoses the workspace anew.
const DIAGNOSIS: (&str, &str) = (
    "diagnosing unknown file modification",
    "Calculating diagnostics...",
);

/// What gopls asks an editor with `workspace/configuration`: its
/// settings for gopls, those of the folder `scope`, or those of no
/// folder in particular when `scope` is empty.
fn question(scope: &str) -> String {
    let mut text = String::from("{\"items\":[{");
    if !scope.is_empty() {
        text.push_str("\"scopeUri\":");
        json::write_str(&mut text, scope);
        text.push(',');
    }
    text.push_str("\"section\":\"gopls\"}]}");
    text
}

/// The error of a server that did not get the settings of the folder
/// `scope`, because of `reason`.
fn failed(scope: &str, reason: &str) -> ResponseError<'static> {
    let message = format!("failed to get workspace configuration from client ({scope}): {reason}");
    ResponseError::new(0, message)
}

/// `workspace/didChangeConfiguration`: the server reads the editor's
/// settings anew. If the settings as they are before that ask to hear
/// of all work, it tells of the diagnosis that follows, which here is
/// over with the request, whatever its answer. It returns nothing if
/// the connection ended meanwhile.
pub fn did_change_configuration<W: Write>(server: &mut Server<W>, job: &Job) -> Option<Reply> {
    let work = server.start(DIAGNOSIS.0, DIAGNOSIS.1)?;
    if !server.views.is_empty() {
        // gopls asks for the settings of each folder with a view, makes
        // the views anew and diagnoses them.
        let text = "rgopls: changes to the settings of a session with views are not built yet";
        server.link.log(Level::Error, text);
    }
    let asked = ask(server, job, "", Server::configure)?;
    work.end(&server.link, DONE);
    Some(asked.map(|()| String::new()))
}

/// Asks an editor that answers such questions for its settings for
/// the folder `scope`, or for no folder when `scope` is empty, on
/// behalf of the request `job`, and has `read` read each element of
/// the answer, settings of its own: gopls's `fetchFolderOptions`. It
/// returns why it did not get them, and nothing if the connection
/// ended meanwhile.
pub fn ask<W, R>(
    server: &mut Server<W>,
    job: &Job,
    scope: &str,
    mut read: R,
) -> Option<Result<(), ResponseError<'static>>>
where
    W: Write,
    R: FnMut(&mut Server<W>, &[u8]),
{
    // gopls does not read the settings that a notification carries.
    if !server.options.can(Ability::Configuration) {
        return Some(Ok(()));
    }
    let asked = server
        .link
        .ask(job, "workspace/configuration", &question(scope));
    let answer = match asked {
        Ok(answer) => answer,
        Err(Refusal::Gone) => return None,
        Err(refusal) => return Some(Err(failed(scope, &refusal.into_error().message))),
    };
    match TypeId::named(ASKS).map(|kind| lsptypes::decode(kind, &answer)) {
        Some(Err(failure)) => {
            let reason = format!("unmarshaling result: {failure}");
            return Some(Err(failed(scope, &reason)));
        }
        Some(Ok(settings)) => {
            for wishes in settings.root().items().filter_map(Value::raw) {
                read(server, wishes);
            }
        }
        // The table of types has the answer of every call of gopls's.
        None => {}
    }
    Some(Ok(()))
}
