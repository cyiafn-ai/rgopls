//! `workspace/didChangeConfiguration`: the editor says that its
//! settings changed, and the server asks it for them. gopls's
//! `DidChangeConfiguration` and `fetchFolderOptions`.

use std::io::Write;

use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::{TypeId, Value};

use super::changed::Turns;
use super::client::Refusal;
use super::options::Ability;
use super::progress::DONE;
use super::round::{self, After};
use super::server::{self, Server};
use super::{folders, view, watch};
use crate::settings::Settings;
use crate::views::Folder;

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
/// settings anew, those of the session and then those of each folder
/// with a view. When a folder has other settings than before, the
/// views are made anew and diagnosed. If the settings as they are
/// before that ask to hear of all work, the server tells of the
/// diagnosis, which is over with the request when no view is made. It
/// returns nothing if the connection ended meanwhile.
pub fn did_change_configuration<W: Write + Send>(
    server: &mut Server<W>,
    job: &Job,
) -> Option<Reply> {
    let work = server.start(DIAGNOSIS.0, DIAGNOSIS.1)?;
    let renewed = match ask(server, job, "", Server::configure)? {
        Ok(()) => {
            watch::by_itself(server);
            renew(server, job)?
        }
        Err(error) => Err(error),
    };
    match renewed {
        Ok(true) => {
            let turns = server.views.iter().map(|view| (view.id, Vec::new()));
            let turns: Turns = turns.collect();
            round::start(server, After::Views, &turns, work);
            // Other settings may find another Go.
            view::check_go_versions(server);
            round::answered(server);
        }
        Ok(false) => work.end(&server.link, DONE),
        Err(error) => {
            work.end(&server.link, DONE);
            return Some(Err(error));
        }
    }
    Some(Ok(String::new()))
}

/// The settings of the folder at `uri`: those of the session, and
/// over them what an editor that answers such questions says of the
/// folder on behalf of the request `job`. The user is shown what is
/// refused of them. gopls's `fetchFolderOptions`. It returns why the
/// editor did not say, and nothing if the connection ended meanwhile.
pub fn settings_of<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    uri: &str,
) -> Option<Result<Settings, ResponseError<'static>>> {
    // The settings of a folder start as those of the session, and
    // belong to its views alone.
    let mut own = server.settings.inherited();
    let asked = ask(server, job, uri, |server, wishes| {
        if let Some(refused) = server::heed(&mut own, wishes) {
            server.tell_user(refused);
        }
    })?;
    Some(asked.map(|()| own))
}

/// Asks for the settings of each folder with a view on behalf of the
/// request `job` and, if any folder has other settings than before,
/// asks the `go` command for the Go environment of each and makes the
/// views anew: the middle of gopls's `DidChangeConfiguration`. It
/// returns whether the views are new, or why they are not though
/// settings changed, and nothing if the connection ended meanwhile.
fn renew<W: Write>(
    server: &mut Server<W>,
    job: &Job,
) -> Option<Result<bool, ResponseError<'static>>> {
    // gopls asks once for each folder as it is written.
    let mut asked: Vec<(String, Settings)> = Vec::new();
    let mut changed = false;
    for place in 0..server.views.len() {
        let Some(dir) = server.views.get(place).map(|view| view.folder.dir.clone()) else {
            continue;
        };
        if asked.iter().any(|(known, _)| *known == dir) {
            continue;
        }
        let own = match settings_of(server, job, &dir)? {
            Ok(own) => own,
            Err(error) => return Some(Err(error)),
        };
        let had = server.views.get(place).map(|view| &view.folder.settings);
        changed |= had != Some(&own);
        asked.push((dir, own));
    }
    if !changed {
        return Some(Ok(false));
    }
    let mut folders = Vec::with_capacity(server.views.len());
    for view in &server.views {
        let dir = &view.folder.dir;
        let Some((_, own)) = asked.iter().find(|(known, _)| known == dir) else {
            continue;
        };
        match folders::go_env(server, job, dir, own) {
            Ok(env) => folders.push(Folder {
                dir: dir.clone(),
                settings: own.clone(),
                env,
            }),
            Err(error) => return Some(Err(ResponseError::new(0, error))),
        }
    }
    view::renew(server, folders);
    Some(Ok(true))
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
