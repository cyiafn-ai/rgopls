//! `workspace/didChangeConfiguration`: the editor says that its
//! settings changed, and the server asks it for them. gopls's
//! `DidChangeConfiguration` and `fetchFolderOptions`.

use std::io::Write;

use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::{TypeId, Value};

use super::client::Refusal;
use super::options::Ability;
use super::server::Server;

/// What gopls asks an editor with `workspace/configuration`: its
/// settings for gopls, those of no folder in particular.
const QUESTION: &str = r#"{"items":[{"section":"gopls"}]}"#;

/// The method of gopls's client that asks. Its result is the type of
/// the answer: a list with the settings for each item asked for.
const ASKS: &str = "Client.Configuration";

/// The error of a change after which the server did not get the
/// settings, because of `reason`.
fn failed(reason: &str) -> ResponseError<'static> {
    let message = format!("failed to get workspace configuration from client (): {reason}");
    ResponseError::new(0, message)
}

/// `workspace/didChangeConfiguration`: the server asks an editor that
/// answers such questions for its settings, reads each element of the
/// answer as settings of its own, and shows the user what it refuses.
/// It returns nothing if the connection ended meanwhile.
pub fn did_change_configuration<W: Write>(server: &mut Server<W>, job: &Job) -> Option<Reply> {
    // gopls does not read the settings that the notification carries.
    if !server.options.can(Ability::Configuration) {
        return Some(Ok(String::new()));
    }
    let answer = match server.link.ask(job, "workspace/configuration", QUESTION) {
        Ok(answer) => answer,
        Err(Refusal::Gone) => return None,
        Err(refusal) => return Some(Err(failed(&refusal.into_error().message))),
    };
    match TypeId::named(ASKS).map(|kind| lsptypes::decode(kind, &answer)) {
        Some(Err(failure)) => {
            let reason = format!("unmarshaling result: {failure}");
            return Some(Err(failed(&reason)));
        }
        Some(Ok(settings)) => {
            for wishes in settings.root().items().filter_map(Value::raw) {
                server.configure(wishes);
            }
        }
        // The table of types has the answer of every call of gopls's.
        None => {}
    }
    Some(Ok(String::new()))
}
