//! The view that answers for a file: gopls's `Session.SnapshotOf` and
//! `Session.FileOf`.

use std::io::Write;

use gocheck::FileInfo;
use jsonrpc::ResponseError;
use lsptypes::Value;
use protocol::{Lines, Position, Range};

use super::changed;
use super::checking::{self, Held};
use super::diagnose;
use super::round;
use super::server::{Server, State};
use super::sync;
use super::view::View;
use crate::golang::File;
use crate::kind::Kind;
use crate::metadata::of_arguments;
use crate::settings::List;
use crate::views;

/// What rgopls answers where a node of a mended tree has no range.
/// gopls then answers or logs positions of its own file set, which
/// differ from run to run.
pub const UNPLACED: &str = "rgopls: a node of the mended tree has no place in the file";

/// Whether `view` has loaded a package that says what the file `uri`
/// is part of: one the `go` command did not make for the file because
/// the file was named, unless the file is a program of its own. The
/// file of the package `builtin` has no package and counts too.
fn holds(view: &View, uri: &str) -> bool {
    let mut of_file = view.packages.graph.for_file(uri);
    view.packages.builtin.as_deref() == Some(uri)
        || of_file.any(|package| !of_arguments(package.id.as_str()) || package.standalone)
}

/// The view gopls takes for the one of the file `uri`, a clean URI,
/// by its place: the best view of the file, or else the first view
/// that loaded a package of it, or else the first view. gopls's
/// `SnapshotOf`. Nothing is returned when there is no view.
pub fn view_of<W: Write + Send>(server: &mut Server<W>, uri: &str) -> Option<usize> {
    if let Some(best) = changed::best(server, uri) {
        return Some(best);
    }
    if server.session.sought(uri).is_some_and(Option::is_some) {
        // The view gopls remembers for the file went when the
        // settings changed. gopls forgets it here, and looks for the
        // best view when it is next asked.
        server.session.lose(uri);
    }
    // gopls waits for each view to load, in order, and stops at the
    // first that has the file: the views after it are not asked.
    for place in 0..server.views.len() {
        diagnose::await_loaded(server, place);
        if server.views.get(place).is_some_and(|view| holds(view, uri)) {
            return Some(place);
        }
    }
    (!server.views.is_empty()).then_some(0)
}

/// The view that answers a question about the file `uri`, by its
/// place: gopls's `FileOf`. The view knows the file from then on,
/// under the URI as it is written, whether the file is there or not.
///
/// # Errors
///
/// gopls's words for a session that is over and for one without a
/// view, with code 0.
pub fn file_of<W: Write + Send>(
    server: &mut Server<W>,
    uri: &str,
) -> Result<usize, ResponseError<'static>> {
    if server.state == State::ShutDown {
        return Err(ResponseError::new(0, "session is shut down".to_owned()));
    }
    // The decoder has read the URI as that of a file.
    let place = protocol::cleaned(uri).unwrap_or_default();
    let Some(at) = view_of(server, &place) else {
        return Err(ResponseError::new(0, "no views".to_owned()));
    };
    if let Some(view) = server.views.get_mut(at) {
        view.read.insert(uri.into());
    }
    Ok(at)
}

/// The URI of the document that `params` name, empty where they name
/// none.
#[must_use]
pub fn document_uri<'t>(params: Option<Value<'t, '_>>) -> &'t str {
    params
        .and_then(|params| params.at(&["textDocument", "uri"]))
        .map_or("", Value::text)
}

/// The view that answers a request about the file `uri`: [`file_of`]
/// once the diagnosis has made the steps that are due by now. gopls
/// diagnoses beside its requests, from the moment a change is taken
/// in, so it has looked at the changed files when a request comes
/// that an editor sent after the answer to the change.
///
/// # Errors
///
/// Those of [`file_of`].
pub fn asked<W: Write + Send>(
    server: &mut Server<W>,
    uri: &str,
) -> Result<usize, ResponseError<'static>> {
    round::step_due(server);
    file_of(server, uri)
}

/// The kind of the file `uri` as the snapshot of the view at `place`
/// takes it: gopls's `Snapshot.FileKind`. A file of no kind that gopls
/// knows by itself is a template where its extension is one of those
/// of the setting `templateExtensions`, with or without the dot.
pub fn kind_of<W: Write + Send>(server: &Server<W>, place: usize, uri: &str) -> Option<Kind> {
    views::kind_of(&server.session, uri).or_else(|| {
        let view = server.views.get(place)?;
        let path = protocol::path_of(uri).unwrap_or_default();
        let ext = gopath::ext(&path);
        let extensions = view.folder.settings.list(List::TEMPLATE_EXTENSIONS);
        let template = |known: &String| ext == known || ext.strip_prefix('.') == Some(known);
        extensions.iter().any(template).then_some(Kind::Tmpl)
    })
}

/// What a request about a Go file finds: the answer made of the file,
/// the kind of a file that is no Go file, or why the file could not be
/// read.
pub enum Read<T> {
    /// The answer.
    Go(T),
    /// The kind, where it is not Go.
    Other(Option<Kind>),
    /// Go's error, where the file is not open and cannot be read.
    Unread(String),
}

/// The answer `answer` makes of the Go file that `params` name in
/// their `textDocument`, with the text the editor has or else the one
/// on disk: what gopls's requests about a file do after `FileOf`, up
/// to `ParseGo`.
///
/// # Errors
///
/// Those of [`asked`].
pub fn read_go<W, T, F>(
    server: &mut Server<W>,
    params: Option<Value<'_, '_>>,
    answer: F,
) -> Result<Read<T>, ResponseError<'static>>
where
    W: Write + Send,
    F: FnOnce(&File) -> T,
{
    let uri = document_uri(params);
    let place = asked(server, uri)?;
    let kind = kind_of(server, place, uri);
    if kind != Some(Kind::Go) {
        return Ok(Read::Other(kind));
    }
    Ok(parse_go(server, uri, answer))
}

/// The answer `answer` makes of the text of the file `uri`, the one
/// the editor has or else the one on disk, and of where its lines
/// start if the file is open.
///
/// # Errors
///
/// Go's, where the file is not open and cannot be read.
pub fn with_text<W, T, F>(server: &Server<W>, uri: &str, answer: F) -> Result<T, String>
where
    F: FnOnce(&[u8], Option<&Lines>) -> T,
{
    if let Some(open) = server.session.overlay(uri) {
        return Ok(answer(open.text(), Some(open.lines())));
    }
    let text = server.session.text(uri)?;
    Ok(answer(&text, None))
}

/// The answer `answer` makes of the Go file `uri`, with the text the
/// editor has or else the one on disk: gopls's `ParseGo`. A file that
/// cannot be read is [`Read::Unread`].
pub fn parse_go<W, T, F>(server: &Server<W>, uri: &str, answer: F) -> Read<T>
where
    F: FnOnce(&File) -> T,
{
    let parsed = server.session.go_file(uri);
    parsed.map_or_else(Read::Unread, |file| Read::Go(answer(&file)))
}

/// What [`in_checked`] gives: the answer made of a Go file, `None`
/// where the repair of the file gave up, and the checked package of
/// the file.
pub type Checked<T> = (Read<Option<T>>, Held);

/// What a request that reads types has besides the file: the server,
/// the view of the file, what the checker found in the file, and its
/// checked package.
pub struct At<'a, W> {
    /// The server.
    pub server: &'a Server<W>,
    /// The view of the file.
    pub view: &'a View,
    /// What the checker found in the file.
    pub info: &'a FileInfo,
    /// The checked package of the file.
    pub held: &'a Held,
}

impl<W> Clone for At<'_, W> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<W> Copy for At<'_, W> {}

impl<W> std::fmt::Debug for At<'_, W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("At")
            .field("view", &self.view.id)
            .finish_non_exhaustive()
    }
}

/// What `answer` makes of the Go file that `asked` names, its checked
/// types and its view, with the checked package of the file: the
/// start of every request that reads types. The answer is `None`
/// where the repair of the file gave up.
///
/// # Errors
///
/// gopls's for a file without a package, and [`checking::UNCHECKED`]
/// for a package whose types are not checked here.
pub fn in_checked<W, T, F>(
    server: &mut Server<W>,
    asked: &Asked<'_>,
    answer: F,
) -> Result<Checked<T>, ResponseError<'static>>
where
    W: Write + Send,
    F: FnOnce(&File, At<'_, W>) -> T,
{
    let held = checking::held(server, asked.view, asked.uri)?;
    let server = &*server;
    let found = server.views.get(asked.view).zip(held.info());
    let Some((view, info)) = found else {
        return Err(ResponseError::new(0, checking::UNCHECKED.to_owned()));
    };
    let at = At {
        server,
        view,
        info,
        held: &held,
    };
    let answer = |file: &File| (!file.stuck()).then(|| answer(file, at));
    let read = parse_go(server, asked.uri, answer);
    Ok((read, held))
}

/// What a request about a place in a file names, and the view that
/// answers for the file.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'t> {
    /// The selection: see [`selection`].
    pub selection: Range,
    /// The file, as the editor wrote it.
    pub uri: &'t str,
    /// Where the view of the file is among the views.
    pub view: usize,
    /// The kind of the file in that view.
    pub kind: Option<Kind>,
}

/// What the parameters `params` of a request about a place in a file
/// name. gopls reads the selection before it looks for the file.
///
/// # Errors
///
/// Those of [`selection`], then those of [`asked`].
pub fn place<'t, W: Write + Send>(
    server: &mut Server<W>,
    params: Option<Value<'t, '_>>,
) -> Result<Asked<'t>, ResponseError<'static>> {
    let selection = selection(params)?;
    let uri = document_uri(params);
    let view = asked(server, uri)?;
    let kind = kind_of(server, view, uri);
    Ok(Asked {
        selection,
        uri,
        view,
        kind,
    })
}

/// What [`place`] says for a request that is not built for assembly
/// and template files: there the error `assembly` or `template`.
///
/// # Errors
///
/// Those of [`place`], then the one of the two for such a file.
pub fn place_built<'t, W: Write + Send>(
    server: &mut Server<W>,
    params: Option<Value<'t, '_>>,
    assembly: &'static str,
    template: &'static str,
) -> Result<Asked<'t>, ResponseError<'static>> {
    let asked = place(server, params)?;
    let unbuilt = match asked.kind {
        Some(Kind::Asm) => assembly,
        Some(Kind::Tmpl) => template,
        Some(Kind::Go | Kind::Mod | Kind::Sum | Kind::Work) | None => return Ok(asked),
    };
    Err(ResponseError::new(0, unbuilt.to_owned()))
}

/// What [`place`] says for a request that only Go files have an
/// answer for: nothing for a file of another kind, whose answer is
/// `null`.
///
/// # Errors
///
/// Those of [`place`], then for a file of a kind that `unbuilt` lists
/// the error beside it: gopls answers there with what is not built.
pub fn place_go<'t, W: Write + Send>(
    server: &mut Server<W>,
    params: Option<Value<'t, '_>>,
    unbuilt: &[(Kind, &'static str)],
) -> Result<Option<Asked<'t>>, ResponseError<'static>> {
    let asked = place(server, params)?;
    let mut listed = unbuilt.iter();
    if let Some((_, error)) = listed.find(|(kind, _)| asked.kind == Some(*kind)) {
        return Err(ResponseError::new(0, (*error).to_owned()));
    }
    Ok((asked.kind == Some(Kind::Go)).then_some(asked))
}

/// The selection that the parameters `params` of a request about a
/// place in a file name: their `range`, which is gopls's own addition
/// to the protocol, or their `position` where the range is missing or
/// all zero. What gopls does with them before it calls the method.
///
/// # Errors
///
/// gopls's words for a position outside the range, with code 0.
fn selection(params: Option<Value<'_, '_>>) -> Result<Range, ResponseError<'static>> {
    let field = |name: &str| params?.field(name);
    let at = sync::position(field("position"));
    let range = sync::range(field("range"));
    if range == Range::default() {
        return Ok(Range { start: at, end: at });
    }
    let key = |position: Position| (position.line, position.character);
    if key(range.start) <= key(at) && key(at) <= key(range.end) {
        return Ok(range);
    }
    let written = |position: Position| format!("{}:{}", position.line, position.character);
    let (place, start, end) = (written(at), written(range.start), written(range.end));
    let message = format!("position {place} is outside the provided range {start}-{end}.");
    Err(ResponseError::new(0, message))
}
