//! `textDocument/codeAction`: gopls's `server.CodeAction`, with the
//! producers of `golang::codeaction`.
//!
//! gopls asks every producer that the request enables. rgopls answers
//! only where each of them is built for the request, and otherwise
//! refuses the request with the first that is not.

use std::io::Write;

use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::Range;

use super::checking::{self, Held};
use super::client::Level;
use super::diagnose;
use super::diagnostics::write_range;
use super::head::Head;
use super::lookup::{self, Read};
use super::options::Ability;
use super::rename::written::{Changes, written_changes};
use super::server::Server;
use super::sync;
use crate::golang::File;
use crate::golang::codeaction::{
    self, Action, Argument, Ask, Command, How, KINDS, Session, TEST, Typed, Unbuilt,
};
use crate::kind::Kind;
use crate::settings::{Flag, Text};
use gosyntax::literal::quote;

/// What the request asks: its file and range, and of its context
/// whether it brings diagnostics and which kinds it wants.
struct Request<'t> {
    /// The file, as the editor wrote it.
    uri: &'t str,
    /// The range.
    range: Range,
    /// Whether the context lists diagnostics.
    diagnosed: bool,
    /// The kinds of the context's `only`.
    only: Vec<&'t str>,
    /// Whether the editor asks of its own accord: trigger kind 2.
    automatic: bool,
}

impl<'t> Request<'t> {
    /// What the parameters `params` ask.
    fn of(params: Option<Value<'t, '_>>) -> Self {
        let field = |name: &str| params?.field(name);
        let context = field("context");
        let of_context = |name: &str| context?.field(name);
        let uri = params.and_then(|params| params.at(&["textDocument", "uri"]));
        let only = of_context("only").into_iter().flat_map(Value::items);
        Self {
            uri: uri.map_or("", Value::text),
            range: sync::range(field("range")),
            diagnosed: of_context("diagnostics").is_some_and(|listed| listed.items().len() > 0),
            only: only.map(Value::text).collect(),
            automatic: of_context("triggerKind").is_some_and(|kind| kind.int() == 2),
        }
    }

    /// The kinds of the producers the request enables, in gopls's order.
    fn enabled(&self) -> Vec<&'static str> {
        KINDS
            .into_iter()
            .filter(|kind| self.enables(kind))
            .collect()
    }

    /// Whether the request enables the producer of `kind`, or of a kind
    /// it is under: gopls's `enabled`. Only `source.test` must be named.
    fn enables(&self, kind: &str) -> bool {
        let wanted = |kind: &str| {
            if !self.only.is_empty() {
                return self.only.contains(&kind);
            }
            kind == if self.automatic { "quickfix" } else { "" }
        };
        let mut kind = kind;
        loop {
            if wanted(kind) {
                return true;
            }
            if kind.is_empty() || kind == TEST {
                return false;
            }
            kind = kind
                .rfind('.')
                .and_then(|dot| kind.get(..dot))
                .unwrap_or("");
        }
    }
}

/// The error for a producer of `kind` that is not built for what
/// `unbuilt` names.
fn refused(kind: &str, unbuilt: Unbuilt) -> ResponseError<'static> {
    let text = format!(
        "rgopls: the code actions {kind} with {} are not built yet",
        unbuilt.0
    );
    ResponseError::new(0, text)
}

/// The code actions for the range of the file that `params` name, as
/// JSON: `null` without any, also for a `go.mod` file without
/// diagnostics and a file of a kind without code actions.
///
/// # Errors
///
/// gopls's for a session without a view, a file it cannot read, a
/// range outside the file and a file without a package where a
/// producer needs one, and a refusal where a producer is not built.
pub fn actions<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let request = Request::of(params);
    let place = lookup::asked(server, request.uri)?;
    match lookup::kind_of(server, place, request.uri) {
        Some(Kind::Mod) if request.diagnosed => {
            Err(refused("for go.mod files", Unbuilt("diagnostics")))
        }
        Some(Kind::Go) => go(server, place, &request),
        Some(Kind::Mod | Kind::Sum | Kind::Work | Kind::Asm | Kind::Tmpl) | None => {
            Ok(String::new())
        }
    }
}

/// The code actions of a Go file.
fn go<W: Write + Send>(server: &mut Server<W>, place: usize, request: &Request<'_>) -> Reply {
    if request.diagnosed {
        return Err(refused("for diagnostics", Unbuilt("diagnostics")));
    }
    // gopls reads the file and places the range before it looks for
    // a package.
    let placed = |file: &File| file.positions(request.range).map(drop);
    match lookup::parse_go(server, request.uri, placed) {
        Read::Go(placed) => placed.map_err(|error| ResponseError::new(0, error.to_string()))?,
        Read::Other(_) => return Ok(String::new()),
        Read::Unread(error) => return Err(ResponseError::new(0, error)),
    }
    let held = if request
        .enabled()
        .iter()
        .any(|kind| codeaction::needs_package(kind))
    {
        Some(checking::held(server, place, request.uri)?)
    } else {
        None
    };
    // gopls's import fixes ask for the metadata of the workspace,
    // which reloads its stale packages first.
    if request.enables("source.organizeImports") {
        diagnose::await_loaded(server, place);
    }
    let server = &*server;
    let generated = lookup::with_text(server, request.uri, |text, _| Head::of(text).is_generated());
    let answer = |file: &File| {
        if file.stuck() {
            return Err(refused(
                "in a file whose repair gave up",
                Unbuilt("such a file"),
            ));
        }
        let span = file
            .positions(request.range)
            .map_err(|error| ResponseError::new(0, error.to_string()))?;
        if request.enables("source.organizeImports")
            && !file.errors().is_empty()
            && let Ok(error) = codeaction::unparsed(file)
        {
            let path = diagnose::path(request.uri);
            let text = format!(
                "imports fixes: allImportsFixes: {path}:{error}\n\tfile={}",
                quote(&path)
            );
            server.link.log(Level::Error, &text);
        }
        produced(server, place, request, held.as_ref(), (file, span))
    };
    let actions = match lookup::parse_go(server, request.uri, answer) {
        Read::Go(found) => found?,
        Read::Other(_) => Vec::new(),
        Read::Unread(error) => return Err(ResponseError::new(0, error)),
    };
    let kept = actions
        .into_iter()
        .filter(|action| generated != Ok(true) || codeaction::kept_in_generated(action.kind));
    let resolves = server.options.can(Ability::ResolveEdits);
    Ok(written(server, request, resolves, kept))
}

/// Whether a file of the package of `held` has a syntax error or the
/// package a type error, as gopls's `ParseErrors` and `TypeErrors`
/// say. A file that cannot be read counts as one with an error.
pub(super) fn flawed<W>(server: &Server<W>, held: &Held) -> bool {
    if !held.checked().errors.is_empty() {
        return true;
    }
    let files = held.package().compiled_go_files.iter();
    files
        .map(|uri| server.session.go_file(uri.as_str()))
        .any(|file| file.map_or(true, |file| !file.errors().is_empty()))
}

/// What the producers of `enabled` offer for the part `span` of `file`.
fn produced<W: Write + Send>(
    server: &Server<W>,
    place: usize,
    request: &Request<'_>,
    held: Option<&Held>,
    (file, span): (&File, (gosyntax::ast::Pos, gosyntax::ast::Pos)),
) -> Result<Vec<Action>, ResponseError<'static>> {
    let Some(view) = server.views.get(place) else {
        return Err(ResponseError::new(0, "no views".to_owned()));
    };
    let typed = match held {
        Some(held) => {
            let info = held
                .info()
                .ok_or_else(|| ResponseError::new(0, checking::UNCHECKED.to_owned()))?;
            let (store, pkg, package) = (view.typed.store(), held.pkg(), held.package());
            Some(Typed {
                info,
                store,
                pkg,
                package,
                flawed: flawed(server, held),
            })
        }
        None => None,
    };
    let compiled = view
        .packages
        .narrowest(request.uri)
        .and_then(|package| package.compiled_go_files.first());
    let package_dir = compiled.map(|uri| uri.as_str().rsplit_once('/').map_or("", |(dir, _)| dir));
    let id = view.id.to_string();
    let settings = &view.folder.settings;
    let session = Session {
        uri: request.uri,
        view: &id,
        goarch: view.port().1,
        package_dir,
        dialogs: server.options.can(Ability::Dialogs),
        moves: (
            settings.flag(Flag::MOVE_TYPE),
            settings.flag(Flag::MOVE_DECLARATION),
        ),
        local: settings.text(Text::LOCAL),
    };
    let ask = Ask {
        file,
        range: request.range,
        span,
        diagnosed: request.diagnosed,
        automatic: request.automatic,
        session,
        typed,
    };
    let mut actions = Vec::new();
    for kind in request.enabled() {
        let offered = codeaction::produce(kind, &ask).map_err(|unbuilt| refused(kind, unbuilt))?;
        actions.extend(offered);
    }
    Ok(actions)
}

/// Writes the location of the request as gopls's `protocol.Location`.
fn write_location(out: &mut String, request: &Request<'_>) {
    write_place(out, request, request.range);
}

/// Writes the location of `range` in the file of `request`.
fn write_place(out: &mut String, request: &Request<'_>, range: Range) {
    out.push_str("{\"uri\":");
    json::write_str(out, request.uri);
    out.push_str(",\"range\":");
    write_range(out, range);
    out.push('}');
}

/// Writes `argument` as JSON.
fn write_argument(out: &mut String, request: &Request<'_>, resolves: bool, argument: &Argument) {
    match argument {
        Argument::Text(text) => json::write_str(out, text),
        Argument::Location => write_location(out, request),
        Argument::Doc => {
            out.push_str("{\"Location\":");
            write_location(out, request);
            out.push_str(",\"ShowDocument\":true}");
        }
        Argument::Fix(name, at) => {
            out.push_str("{\"Fix\":");
            json::write_str(out, name);
            out.push_str(",\"Location\":");
            write_place(out, request, at.unwrap_or(request.range));
            out.push_str(if resolves {
                ",\"ResolveEdits\":true}"
            } else {
                ",\"ResolveEdits\":false}"
            });
        }
        Argument::Signature { params, results } => {
            out.push_str("{\"Location\":");
            write_location(out, request);
            out.push_str(",\"NewParams\":");
            write_indexes(out, params.iter().copied());
            out.push_str(",\"NewResults\":");
            write_indexes(out, 0..*results);
            out.push_str(if resolves {
                ",\"ResolveEdits\":true}"
            } else {
                ",\"ResolveEdits\":false}"
            });
        }
        Argument::Tags { add } => {
            out.push_str(if *add {
                "{\"Modification\":\"add\""
            } else {
                "{\"Modification\":\"remove\""
            });
            out.push_str(",\"URI\":");
            json::write_str(out, request.uri);
            out.push_str(",\"Range\":");
            write_range(out, request.range);
            out.push_str(if *add {
                ",\"Add\":\"json\""
            } else {
                ",\"Add\":\"\""
            });
            out.push_str(",\"AddOptions\":\"\",\"Remove\":\"\",\"RemoveOptions\":\"\",\"Clear\":");
            out.push_str(if *add { "false" } else { "true" });
            out.push_str(",\"ClearOptions\":false,\"Overwrite\":false,\"SkipUnexportedFields\":false,\"Transform\":\"\",\"ValueFormat\":\"\"}");
        }
    }
}

/// Writes `indexes` as a JSON array, or `null` for none, as Go writes
/// a nil slice.
fn write_indexes(out: &mut String, indexes: impl ExactSizeIterator<Item = usize>) {
    if indexes.len() == 0 {
        out.push_str("null");
        return;
    }
    out.push('[');
    for (at, index) in indexes.enumerate() {
        if at > 0 {
            out.push(',');
        }
        out.push_str(&index.to_string());
    }
    out.push(']');
}

/// Writes `command` as gopls's `protocol.Command`.
fn write_command(out: &mut String, request: &Request<'_>, resolves: bool, command: &Command) {
    out.push_str("{\"title\":");
    json::write_str(out, &command.title);
    out.push_str(",\"command\":");
    json::write_str(out, command.name);
    out.push_str(",\"arguments\":[");
    for (at, argument) in command.arguments.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        write_argument(out, request, resolves, argument);
    }
    out.push_str("]}");
}

/// `actions` as the JSON of gopls's `[]protocol.CodeAction`, which is
/// `null` without any. A fix goes into `data` for an editor that
/// resolves edits, and is a command for any other.
fn written<W>(
    server: &Server<W>,
    request: &Request<'_>,
    resolves: bool,
    actions: impl Iterator<Item = Action>,
) -> String {
    let mut out = String::new();
    for action in actions {
        out.push_str(if out.is_empty() {
            "[{\"title\":"
        } else {
            ",{\"title\":"
        });
        json::write_str(&mut out, &action.title);
        out.push_str(",\"kind\":");
        json::write_str(&mut out, action.kind);
        match &action.how {
            How::Command(command) => {
                out.push_str(",\"command\":");
                write_command(&mut out, request, resolves, command);
            }
            How::Resolvable(command) => {
                out.push_str(if resolves {
                    ",\"data\":"
                } else {
                    ",\"command\":"
                });
                write_command(&mut out, request, resolves, command);
            }
            How::Edit(edits) => {
                let mut changes = Changes::new();
                changes.insert(request.uri.to_owned(), edits.clone());
                out.push_str(",\"edit\":");
                out.push_str(&written_changes(server, &changes, &[]));
            }
        }
        out.push('}');
    }
    if !out.is_empty() {
        out.push(']');
    }
    out
}
