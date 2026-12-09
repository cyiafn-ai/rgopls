//! What an editor tells of its files: `textDocument/didOpen`,
//! `didChange`, `didSave` and `didClose`, and
//! `workspace/didChangeWatchedFiles`. gopls's
//! `internal/server/text_synchronization.go`.

use std::io::Write;

use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::Value;
use protocol::{Lines, Mapper, Position, Range};

use super::client::Level;
use super::progress::DONE;
use super::server::{Server, State};
use super::session::{self, Action, Modification};
use super::{diagnostics, folders, watch};
use crate::kind::Kind;

/// Where a change to the files comes from: gopls's
/// `ModificationSource`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    /// A `didOpen`.
    Open,
    /// A `didChange`.
    Change,
    /// A `didChangeWatchedFiles`.
    Disk,
    /// A `didSave`.
    Save,
    /// A `didClose`.
    Close,
}

impl Cause {
    /// The title of the work that diagnoses the files after the change.
    const fn title(self) -> &'static str {
        match self {
            Self::Open => "diagnosing opened files",
            Self::Change => "diagnosing changed files",
            Self::Disk => "diagnosing files changed on disk",
            Self::Save => "diagnosing saved files",
            Self::Close => "diagnosing close files",
        }
    }
}

/// The first news of that work.
const DIAGNOSIS: &str = "Calculating file diagnostics...";

/// The file kind of an event that says a file was created.
const CREATED: i64 = 1;

/// An error with code 0, which is what gopls answers with an error
/// that has no code of its own.
fn failed<M: Into<String>>(message: M) -> ResponseError<'static> {
    ResponseError::new(0, message.into())
}

/// The field at `path` of `params`, or nothing without parameters.
fn at<'t, 'a>(params: Option<Value<'t, 'a>>, path: &[&str]) -> Option<Value<'t, 'a>> {
    params?.at(path)
}

/// The string at `path` of `params`, which is empty when it is
/// missing, as in Go.
fn text<'t>(params: Option<Value<'t, '_>>, path: &[&str]) -> &'t str {
    at(params, path).map_or("", Value::text)
}

/// The version at `path` of `params`. The decoder has refused a number
/// that Go's `int32` does not hold.
fn version(params: Option<Value<'_, '_>>, path: &[&str]) -> i32 {
    let number = at(params, path).map_or(0, Value::int);
    i32::try_from(number).unwrap_or_default()
}

/// The position that `value` holds.
fn position(value: Option<Value<'_, '_>>) -> Position {
    let number = |name: &str| {
        let number = at(value, &[name]).map_or(0, Value::int);
        u32::try_from(number).unwrap_or_default()
    };
    Position {
        line: number("line"),
        character: number("character"),
    }
}

/// `textDocument/didOpen`: the editor has the file open and sends its
/// text. While the server has no view, it first tries to make one of
/// the directory of the file. It returns nothing if the connection
/// ended meanwhile.
pub fn did_open<W: Write + Send>(
    server: &mut Server<W>,
    job: &Job,
    params: Option<Value<'_, '_>>,
) -> Option<Reply> {
    let uri = text(params, &["textDocument", "uri"]);
    // The decoder has read the URI as that of a file.
    let dir = protocol::dir_path(uri).unwrap_or_default();
    // gopls makes a view of the directory only while it has none.
    if server.views.is_empty() {
        let folder = folders::Folder {
            uri: protocol::uri_from_path(&dir),
            name: protocol::base(&dir).into(),
        };
        folders::add(server, job, &[folder])?;
    }
    let opened = Action::Open(
        version(params, &["textDocument", "version"]),
        text(params, &["textDocument", "text"]).into(),
        Kind::of_language(text(params, &["textDocument", "languageId"])),
    );
    let mut changes = [Modification {
        uri,
        action: opened,
    }];
    modify(server, job, Cause::Open, &mut changes)
}

/// The range the content change `change` names, if it names one.
fn range_of(change: Value<'_, '_>) -> Option<Range> {
    let range = change.field("range").and_then(Value::pointee)?;
    Some(Range {
        start: position(range.field("start")),
        end: position(range.field("end")),
    })
}

/// What the content changes `changes`, of which there is one at least,
/// make of the file `uri` in its version `version`: gopls's
/// `changedText`. One change without a range is the whole text. One
/// change of a range in an open file is an edit, which is made in
/// place. Any others are made one after the other to a copy of the
/// text the editor has, or to the file on disk if it is not open.
fn changed<'t, W>(
    server: &Server<W>,
    uri: &str,
    version: i32,
    changes: Value<'t, '_>,
) -> Result<Action<'t>, ResponseError<'static>> {
    let mut items = changes.items();
    let is_nil = |change: Value<'_, '_>, name| change.field(name).is_none_or(Value::is_nil);
    if let (1, Some(only)) = (items.len(), items.next()) {
        let new = text(Some(only), &["text"]);
        if is_nil(only, "range") && is_nil(only, "rangeLength") {
            return Ok(Action::Change(version, new.into()));
        }
        let edit = range_of(only).and_then(|range| server.session.splice(uri, range, new));
        if let Some(edit) = edit {
            let edit = edit.map_err(|error| failed(error.to_string()))?;
            return Ok(Action::Edit(version, edit));
        }
    }
    rewritten(server, uri, changes).map(|content| Action::Change(version, content))
}

/// The text of the file `uri` after the content changes `changes`,
/// each of a range, are made to it one after the other.
fn rewritten<W>(
    server: &Server<W>,
    uri: &str,
    changes: Value<'_, '_>,
) -> Result<Vec<u8>, ResponseError<'static>> {
    let found = server.session.text(uri);
    let mut content =
        found.map_err(|error| ResponseError::internal(&format!("file not found ({error})")))?;
    // The text is read for its lines once, and each change reads its
    // own new bytes.
    let mut lines = Lines::of(&content);
    for change in changes.items() {
        let Some(range) = range_of(change) else {
            return Err(ResponseError::internal("unexpected nil range for change"));
        };
        let offsets = Mapper::with_lines(&content, &lines).range_offsets(range);
        let (start, end) = offsets.map_err(|error| failed(error.to_string()))?;
        let new = text(Some(change), &["text"]);
        content.to_mut().splice(start..end, new.bytes());
        lines.replaced(&content, start, end, new.len());
    }
    Ok(content.into_owned())
}

/// `textDocument/didChange`: the editor changed the text of an open
/// file. It returns nothing if the connection ended meanwhile.
pub fn did_change<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    params: Option<Value<'_, '_>>,
) -> Option<Reply> {
    let uri = text(params, &["textDocument", "uri"]);
    let changes = at(params, &["contentChanges"]).filter(|changes| changes.items().len() > 0);
    let Some(changes) = changes else {
        let error = ResponseError::internal("no content changes provided");
        return Some(Err(error));
    };
    let version = version(params, &["textDocument", "version"]);
    let action = match changed(server, uri, version, changes) {
        Ok(action) => action,
        Err(error) => return Some(Err(error)),
    };
    modify(
        server,
        job,
        Cause::Change,
        &mut [Modification { uri, action }],
    )
}

/// `textDocument/didSave`: the editor wrote an open file to disk, and
/// may say what it wrote. It returns nothing if the connection ended
/// meanwhile.
pub fn did_save<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    params: Option<Value<'_, '_>>,
) -> Option<Reply> {
    let uri = text(params, &["textDocument", "uri"]);
    let written = at(params, &["text"])
        .and_then(Value::pointee)
        .map(Value::text);
    let action = Action::Save(written);
    modify(
        server,
        job,
        Cause::Save,
        &mut [Modification { uri, action }],
    )
}

/// `textDocument/didClose`: the editor closed a file. It returns
/// nothing if the connection ended meanwhile.
pub fn did_close<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    params: Option<Value<'_, '_>>,
) -> Option<Reply> {
    let uri = text(params, &["textDocument", "uri"]);
    let action = Action::Close;
    modify(
        server,
        job,
        Cause::Close,
        &mut [Modification { uri, action }],
    )
}

/// `workspace/didChangeWatchedFiles`: files changed on disk. It
/// returns nothing if the connection ended meanwhile.
pub fn did_change_watched_files<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    params: Option<Value<'_, '_>>,
) -> Option<Reply> {
    let events = at(params, &["changes"]);
    let events = || events.into_iter().flat_map(Value::items);
    let created: Vec<&str> = events()
        .filter(|event| at(Some(*event), &["type"]).map_or(0, Value::int) == CREATED)
        .map(|event| text(Some(event), &["uri"]))
        .collect();
    let mut changes: Vec<Modification<'_>> = events()
        .map(|event| Modification {
            uri: text(Some(event), &["uri"]),
            action: Action::OnDisk,
        })
        .collect();
    // gopls takes a change that names other files than those of
    // modules for a whole tree that changed, such as another branch
    // checked out, and does not look at each module of it.
    let modules = changes.iter().all(|change| is_module_data(change.uri));
    let made = if modules { created } else { Vec::new() };
    settle(server, job, Cause::Disk, &mut changes, &made)
}

/// Whether `uri` names a file that holds what a module or a workspace
/// needs.
fn is_module_data(uri: &str) -> bool {
    session::is_named(uri, &["go.mod", "go.sum", "go.work", "go.work.sum"])
}

/// Takes in `changes` to the files, which have the cause `cause`, on
/// behalf of the request `job`.
fn modify<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    cause: Cause,
    changes: &mut [Modification<'_>],
) -> Option<Reply> {
    let saved: Vec<&str> = changes
        .iter()
        .filter(|change| matches!(change.action, Action::Save(_)))
        .map(|change| change.uri)
        .collect();
    settle(server, job, cause, changes, &saved)
}

/// Takes in `changes` to the files, which have the cause `cause`, on
/// behalf of the request `job`, and returns its answer: gopls's
/// `didModifyFiles`. `made` are the files of the changes that were
/// saved or created. If the settings ask to hear of all work, it tells
/// of the diagnosis that follows, whatever comes of the changes. It
/// returns nothing if the connection ended meanwhile.
fn settle<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    cause: Cause,
    changes: &mut [Modification<'_>],
    made: &[&str],
) -> Option<Reply> {
    let work = server.start(cause.title(), DIAGNOSIS)?;
    let answer = take_in(server, job, cause, changes, made)?;
    work.end(&server.link, DONE);
    Some(answer)
}

/// Looks at each file of `made`, files that were saved or created,
/// that is a `go.mod` or a `go.work`: gopls asks the user whether to
/// look for vulnerabilities when what the file requires has changed.
/// Only the failure to read the file is built here.
fn check_dependencies<W: Write>(server: &Server<W>, made: &[&str]) {
    // The choice of gopls's that asks: its default.
    const PROMPT: &str = "Prompt";
    if server.settings.choice(crate::settings::Choice::VULNCHECK) != PROMPT {
        return;
    }
    let mut seen: Vec<&str> = Vec::new();
    for &uri in made {
        if !session::is_module_file(uri) || seen.contains(&uri) {
            continue;
        }
        seen.push(uri);
        // The decoder has read the URI as that of a file.
        let path = protocol::path_of(uri).unwrap_or_default();
        if let Err(error) = session::read(&path) {
            let text = format!("getting dependency hashes failed: {error}");
            server.link.log(Level::Error, &text);
        }
    }
}

/// The part of [`settle`] between the start and the end of the work.
fn take_in<W: Write>(
    server: &mut Server<W>,
    job: &Job,
    cause: Cause,
    changes: &mut [Modification<'_>],
    made: &[&str],
) -> Option<Reply> {
    if server.state == State::ShutDown {
        return Some(Err(failed("server is shut down")));
    }
    if !server.views.is_empty() {
        // gopls would hand the changes to its views, load the packages
        // of the files and diagnose them.
        let text = "rgopls: changes to files in a session with views are not built yet";
        server.link.log(Level::Error, text);
        return Some(Ok(String::new()));
    }
    server.touched = true;
    check_dependencies(server, made);
    if let Err(message) = server.session.modify(changes) {
        return Some(Err(failed(message)));
    }
    for change in &*changes {
        // gopls sends the diagnostics of a file anew after each change
        // to it, also when they are the same.
        diagnostics::owe(server, change.uri);
        // The first time a file is changed gopls warns if the file is
        // generated, which only a view can tell. It looks for the
        // view under the URI it has remembered since the file was
        // last diagnosed, so nothing new is remembered here.
        if cause == Cause::Change && !server.edited.contains(change.uri) {
            server.edited.insert(change.uri.into());
            return Some(Err(failed("no views")));
        }
    }
    diagnostics::publish(server);
    Some(watch::update(server, job)?.map(|()| String::new()))
}
