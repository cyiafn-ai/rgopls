//! The folders of a workspace, each of which gopls makes a view of:
//! its `addFolders` and `addView`. A folder gets a view when the `go`
//! command tells the Go environment of the folder.

use std::borrow::Cow;
use std::io::Write;
use std::mem;

use gosyntax::literal::quote;
use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::Value;

use super::client::Level;
use super::options::Ability;
use super::progress::{DONE, Work};
use super::server::{Server, State};
use super::view::{self, Refused, View};
use super::{diagnose, fresh, round, watch, workspace};
use crate::gocommand;
use crate::settings::Settings;
use crate::views::GoEnv;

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
    let own = match workspace::settings_of(server, job, uri)? {
        Ok(own) => own,
        Err(error) => return because(error.message.into_owned()),
    };
    // gopls asks the command also after `shutdown`, and only then
    // finds that its session takes no view any more.
    match go_env(server, job, uri, &own) {
        Ok(env) => Some(view::create(server, uri, own, env)),
        Err(error) => because(error),
    }
}

/// The Go environment of the folder at `uri`, whose settings are
/// `own`, as the `go` command tells it on behalf of the request
/// `job`: the part of gopls's `newFolder` that can fail.
///
/// # Errors
///
/// What gopls says when the command does not tell.
pub fn go_env<W>(
    server: &Server<W>,
    job: &Job,
    uri: &str,
    own: &Settings,
) -> Result<GoEnv, String> {
    // gopls runs `go env` in the folder, and gives up before it starts
    // the command when the request was cancelled meanwhile.
    if job.is_cancelled() {
        return Err("err: context canceled: stderr: ".into());
    }
    let dir = protocol::path_of(uri).unwrap_or_default();
    gocommand::fetch(&server.host, &dir, own, &|| job.is_cancelled())
}

/// Loads the packages of the view at `place`, which was just made,
/// and tells the editor what the view says of its files after that:
/// gopls's first load of a view and the diagnosis that goes with it,
/// which it does not wait with.
fn load_view<W: Write + Send>(server: &mut Server<W>, place: usize) {
    let report = diagnose::whole(server, place);
    fresh::tell(server, place, report);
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

/// Takes away the views of the folder `uri`, as gopls reads the URI
/// of a folder, and returns whether there was one: gopls's
/// `RemoveView`. A session that was shut down has none to look
/// through.
fn remove<W: Write>(server: &mut Server<W>, uri: &str) -> bool {
    if server.state == State::ShutDown {
        return false;
    }
    // gopls forgets where it looked for views before.
    server.session.forget();
    let views = mem::take(&mut server.views);
    let (gone, kept): (Vec<View>, Vec<View>) =
        views.into_iter().partition(|view| view.folder.dir == uri);
    server.views = kept;
    let removed = gone.len();
    for view in gone {
        // gopls diagnoses a view that goes to the end, if it has begun.
        round::outlive(server, view);
    }
    if removed != 1 {
        let text = format!("removing view: removed {removed} views, want exactly 1");
        server.link.log(Level::Error, &text);
    }
    removed > 0
}

/// `workspace/didChangeWorkspaceFolders`: the editor closed some of its
/// folders and opened others. gopls's `DidChangeWorkspaceFolders`. It
/// returns nothing if the connection ended meanwhile.
///
/// The first folder that goes and has no view is an error, and the
/// folders after it are left alone, those that come as well.
pub fn did_change<W: Write + Send>(
    server: &mut Server<W>,
    job: &Job,
    params: Option<Value<'_, '_>>,
) -> Option<Reply> {
    let of = |name| listed(params.and_then(|params| params.at(&["event", name])));
    // gopls passes over a folder that is no file: it never tried one.
    let gone = of("removed");
    for folder in gone
        .iter()
        .filter(|folder| folder.uri.starts_with("file://"))
    {
        let uri = &folder.uri;
        let failed = match protocol::parse_document_uri(uri) {
            Err(error) => format!("invalid folder {}: {error}", quote(uri)),
            Ok(read) if remove(server, &read) => continue,
            Ok(_) => format!("view {} for {uri} not found", quote(&folder.name)),
        };
        return Some(Err(ResponseError::new(0, failed)));
    }
    add(server, job, &of("added"))?;
    Some(Ok(String::new()))
}
