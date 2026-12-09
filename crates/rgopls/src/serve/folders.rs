//! The folders of a workspace, each of which gopls makes a view of:
//! its `addFolders` and `addView`. A folder gets a view when the `go`
//! command tells the Go environment of the folder.

use std::borrow::Cow;
use std::io::Write;

use gosyntax::literal::quote;
use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::Value;

use super::client::Level;
use super::options::Ability;
use super::progress::{DONE, Work};
use super::server::{self, Server, State};
use super::view::{self, Refused};
use super::{diagnose, diagnostics, watch, workspace};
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

/// The title and the first news of the work around the folders: gopls
/// loads them and diagnoses what it loaded.
const LOAD: (&str, &str) = (
    "diagnosing initial workspace load",
    "Calculating diagnostics for initial workspace load...",
);

/// The same for the work on one folder.
const SETUP: (&str, &str) = ("Setting up workspace", "Loading packages...");

/// Makes a view of the folder at `uri` on behalf of the request `job`
/// and returns its place among the views, or why there is none:
/// gopls's `addView`. It asks an editor that answers such questions
/// for the settings of the folder first, and shows the user what it
/// refuses of them, and then the `go` command for the Go environment
/// of the folder. It returns nothing if the connection ended
/// meanwhile.
fn add_view<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    uri: &str,
) -> Option<Result<usize, Refused>> {
    let because = |why: String| Some(Err(Refused::Because(why)));
    if server.state < State::Initialized {
        return because("addView called before server initialized".into());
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
        return because(error.message.into_owned());
    }
    // gopls runs `go env` in the folder, and gives up before it starts
    // the command when the request was cancelled meanwhile.
    if job.is_cancelled() {
        return because("err: context canceled: stderr: ".into());
    }
    let dir = protocol::path_of(uri).unwrap_or_default();
    // gopls asks the command also after `shutdown`, and only then
    // finds that its session takes no view any more.
    match gocommand::fetch(&server.host, &dir, &own, &|| job.is_cancelled()) {
        Ok(env) => Some(view::create(server, uri, own, env)),
        Err(error) => because(error),
    }
}

/// Loads the packages of the view at `place`, which was just made,
/// and tells the editor what the view says of its files after that:
/// gopls's first load of a view and the diagnosis that goes with it.
fn load_view<W: Write + Send>(server: &mut Server<W>, place: usize) {
    // gopls counts every load of its process to name it in the log.
    server.loads += 1;
    let Some(view) = server.views.get(place) else {
        return;
    };
    let diagnose::Diagnosis { report, mut read } = diagnose::first(server, view, server.loads);
    let id = view.id;
    diagnostics::update(server, id, report);
    // gopls then reads every file it has said something of.
    read.extend(server.told.keys().cloned());
    if let Some(view) = server.views.get_mut(place) {
        view.read = read;
    }
}

/// Whether gopls takes the folder `uri` for one it has added.
fn is_added<W: Write>(server: &Server<W>, uri: &str) -> bool {
    view::place(server, uri).is_some_and(|place| server.session.has_view(&place))
}

/// A folder as it is written and as the URI of a file.
type Wanted<'a> = (&'a str, Cow<'a, str>);

/// The folders of `folders` that gopls makes a view of, each as it is
/// written and as the URI of a file. The others are logged: a folder
/// whose URI is none of a file, and one gopls takes for a folder it has
/// a view of.
fn wanted<'a, W: Write>(server: &Server<W>, folders: &'a [Folder]) -> Vec<Wanted<'a>> {
    let mut tried = Vec::new();
    for folder in folders {
        let name = quote(&folder.name);
        let skipped = match protocol::parse_document_uri(&folder.uri) {
            Err(error) => {
                format!("skip adding virtual folder {name} - invalid folder URI: {error}")
            }
            Ok(uri) if is_added(server, &uri) => format!(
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
    tried
}

/// Makes a view of each folder of `folders` on behalf of the request
/// `job`, loads its packages, and tells the user of the folders it has
/// no view of: gopls's `addFolders`. It skips a folder whose URI is
/// none of a file, and one gopls takes for a folder it has a view of.
/// The work on each folder is told to the editor, and with the setting
/// `verboseWorkDoneProgress` the work around them all. It returns
/// nothing if the connection ended meanwhile.
pub fn add<W: Write + Send>(server: &mut Server<W>, job: &Job, folders: &[Folder]) -> Option<()> {
    let tried = wanted(server, folders);
    let load = server.start(LOAD.0, LOAD.1)?;
    let reports = server.options.can(Ability::WorkDoneProgress);
    // The folders that have no view, each with why, in the order they
    // were first tried. gopls lists them in the order of a Go map.
    let mut failed: Vec<(&str, String)> = Vec::new();
    let before = server.views.len();
    for (written, uri) in &tried {
        let work = Work::start(&server.link, reports, SETUP.0, SETUP.1)?;
        let error = match add_view(server, job, uri)? {
            Ok(place) => {
                load_view(server, place);
                work.end(&server.link, "Finished loading packages.");
                continue;
            }
            // gopls leaves the work on a folder whose directory has a
            // view unended, and takes the folder for no failure.
            Err(Refused::Exists) => continue,
            Err(Refused::Because(error)) => error,
        };
        work.end(&server.link, &format!("Error loading packages: {error}"));
        match failed.iter_mut().find(|(known, _)| known == written) {
            Some((_, why)) => *why = error,
            None => failed.push((written, error)),
        }
    }
    if let Err(error) = watch::update(server, job)? {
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
            "Error loading workspace folders (expected {}, got {})\n",
            tried.len(),
            server.views.len() - before,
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
/// Taking a view away is not built, so the first folder that goes and
/// is a file is an error as if no folder had a view, and the folders
/// that came with it are not tried.
pub fn did_change<W: Write + Send>(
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
        if !server.views.is_empty() {
            let text = "rgopls: taking away a folder in a session with views is not built yet";
            server.link.log(Level::Error, text);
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
