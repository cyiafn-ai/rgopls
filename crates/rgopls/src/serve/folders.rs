//! The folders of a workspace, each of which gopls makes a view of:
//! its `addFolders`, `addView` and `updateWatchedDirectories`. No view
//! is built here yet, so every try at one fails, as it does in gopls
//! when the `go` command is missing or does not answer.

use std::io::Write;

use gosyntax::literal::quote;
use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::Value;

use super::client::{Level, Refusal};
use super::options::Ability;
use super::progress::{DONE, Work};
use super::server::{self, Server, State};
use super::workspace;
use crate::gocommand;

/// A folder an editor has open: the protocol's `WorkspaceFolder`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// Where it is, as the editor wrote it.
    pub uri: String,
    /// What the editor calls it.
    pub name: String,
}

/// The folders of the list `list` an editor sent, or none without a
/// list.
pub fn listed(list: Option<Value<'_, '_>>) -> Vec<Folder> {
    let text = |value: Option<Value<'_, '_>>| value.map_or("", Value::text).to_owned();
    let folder = |folder: Value<'_, '_>| Folder {
        uri: text(folder.field("uri")),
        name: text(folder.field("name")),
    };
    list.into_iter()
        .flat_map(Value::items)
        .map(folder)
        .collect()
}

/// The registration for changes to the files that every workspace
/// watches, also one without a folder.
const WATCH: &str = concat!(
    r#"{"registrations":[{"id":"workspace/didChangeWatchedFiles-0","#,
    r#""method":"workspace/didChangeWatchedFiles","#,
    r#""registerOptions":{"watchers":[{"globPattern":"**/*.{mod,work}","kind":7}]}}]}"#,
);

/// The title and the first news of the work around the folders: gopls
/// loads them and diagnoses what it loaded.
const LOAD: (&str, &str) = (
    "diagnosing initial workspace load",
    "Calculating diagnostics for initial workspace load...",
);

/// The same for the work on one folder.
const SETUP: (&str, &str) = ("Setting up workspace", "Loading packages...");

/// Tries to make a view of the folder at `uri` on behalf of the
/// request `job`, and returns why there is none: gopls's `addView`. It
/// asks an editor that answers such questions for the settings of the
/// folder first, and shows the user what it refuses of them. It
/// returns nothing if the connection ended meanwhile.
fn add_view<W: Write>(server: &mut Server<W>, job: &Job, uri: &str) -> Option<String> {
    if server.state < State::Initialized {
        return Some("addView called before server initialized".into());
    }
    // The settings of a folder start as those of the session, and
    // belong to its view alone.
    let mut own = server.settings.clone();
    let asked = workspace::ask(server, job, uri, |server, wishes| {
        if let Some(refused) = server::heed(&mut own, wishes) {
            server.tell_user(refused);
        }
    })?;
    if let Err(error) = asked {
        return Some(error.message.into_owned());
    }
    // gopls runs `go env` in the folder, and gives up before it starts
    // the command when the request was cancelled meanwhile.
    if job.is_cancelled() {
        return Some("err: context canceled: stderr: ".into());
    }
    let dir = protocol::path_of(uri).unwrap_or_default();
    if let Err(error) = gocommand::fetch(&server.host, &dir, &own, &|| job.is_cancelled()) {
        return Some(error);
    }
    // gopls asks the command also after `shutdown`, and only then
    // finds that its session takes no view any more.
    if server.state == State::ShutDown {
        return Some("session is shut down".into());
    }
    // The view itself, which gopls makes of the folder and its Go
    // environment and then loads, is not built.
    Some("rgopls: views of folders are not built yet".into())
}

/// Registers for changes to the files every workspace watches, once,
/// with an editor that lets the server register, on behalf of the
/// request `job`: gopls's `updateWatchedDirectories` for a workspace
/// without views, whose files to watch never change. It returns the
/// editor's refusal, and nothing if the connection ended meanwhile.
pub fn watch<W: Write>(
    server: &mut Server<W>,
    job: &Job,
) -> Option<Result<(), ResponseError<'static>>> {
    if server.watching || !server.options.can(Ability::DynamicWatchedFiles) {
        return Some(Ok(()));
    }
    // gopls takes the files for watched before the editor answers.
    server.watching = true;
    match server.link.ask(job, "client/registerCapability", WATCH) {
        Ok(_) => Some(Ok(())),
        Err(Refusal::Gone) => None,
        Err(refusal) => Some(Err(refusal.into_error())),
    }
}

/// Tries to make a view of each folder of `folders` on behalf of the
/// request `job`, and tells the user of those it has none of: gopls's
/// `addFolders`. It skips a folder whose URI is none of a file, and one
/// gopls takes for a folder it has a view of. The work on each folder
/// is told to the editor, and with the setting
/// `verboseWorkDoneProgress` the work around them all. It returns
/// nothing if the connection ended meanwhile.
pub fn add<W: Write>(server: &mut Server<W>, job: &Job, folders: &[Folder]) -> Option<()> {
    let mut tried = Vec::new();
    for folder in folders {
        let name = quote(&folder.name);
        let skipped = match protocol::parse_document_uri(&folder.uri) {
            Err(error) => {
                format!("skip adding virtual folder {name} - invalid folder URI: {error}")
            }
            Ok(uri) if server.session.has_view(&uri) => format!(
                "skip adding the already added folder {name} - its view has been created before"
            ),
            Ok(uri) => {
                tried.push((&*folder.uri, uri));
                continue;
            }
        };
        server
            .link
            .log(Level::Warning, &format!("{skipped}\n\tlevel=2"));
    }
    let load = server.start(LOAD.0, LOAD.1)?;
    let reports = server.options.can(Ability::WorkDoneProgress);
    // The folders that have no view, each with why, in the order they
    // were first tried. gopls lists them in the order of a Go map.
    let mut failed: Vec<(&str, String)> = Vec::new();
    for (written, uri) in &tried {
        let work = Work::start(&server.link, reports, SETUP.0, SETUP.1)?;
        let error = add_view(server, job, uri)?;
        work.end(&server.link, &format!("Error loading packages: {error}"));
        match failed.iter_mut().find(|(known, _)| known == written) {
            Some((_, why)) => *why = error,
            None => failed.push((written, error)),
        }
    }
    if let Err(error) = watch(server, job)? {
        // gopls does not log that a request was cancelled.
        if !job.is_cancelled() {
            let message = &error.message;
            let text = format!("failed to register for file watching notifications: {message}");
            server.link.log(Level::Error, &text);
        }
    }
    // gopls writes no message on behalf of a request that was
    // cancelled, but for those that tell of work.
    if !failed.is_empty() && !job.is_cancelled() {
        let mut text = format!(
            "Error loading workspace folders (expected {}, got 0)\n",
            tried.len()
        );
        for (uri, error) in failed {
            text.extend(["failed to load view for ", uri, ": ", &error, "\n"]);
        }
        server.link.show(Level::Error, &text);
    }
    load.end(&server.link, DONE);
    Some(())
}

/// `workspace/didChangeWorkspaceFolders`: the editor closed some of its
/// folders and opened others. gopls's `DidChangeWorkspaceFolders`. It
/// returns nothing if the connection ended meanwhile.
///
/// No folder has a view yet, so the first folder that goes and is a
/// file is an error, and the folders that came with it are not tried.
pub fn did_change<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    params: Option<Value<'_, '_>>,
) -> Option<Reply> {
    let of = |name| listed(params.and_then(|params| params.at(&["event", name])));
    // gopls passes over a folder that is no file: it never tried one.
    let gone = of("removed");
    if let Some(folder) = gone.iter().find(|folder| folder.uri.starts_with("file://")) {
        let uri = &folder.uri;
        if let Err(error) = protocol::parse_document_uri(uri) {
            let message = format!("invalid folder {}: {error}", quote(uri));
            return Some(Err(ResponseError::new(0, message)));
        }
        // gopls looks through its views for the one of the folder,
        // which makes it forget where it looked for views before.
        // After shutdown it does not look.
        if server.state != State::ShutDown {
            server.session.forget();
            let text = "removing view: removed 0 views, want exactly 1";
            server.link.log(Level::Error, text);
        }
        let message = format!("view {} for {uri} not found", quote(&folder.name));
        return Some(Err(ResponseError::new(0, message)));
    }
    add(server, job, &of("added"))?;
    Some(Ok(String::new()))
}
