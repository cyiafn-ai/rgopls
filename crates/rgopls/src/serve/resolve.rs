//! `codeAction/resolve`: gopls's `server.ResolveCodeAction`, which runs
//! the command in the `data` of a code action to find its edits, and
//! answers with the command instead where that fails.
//!
//! Only the fixes of `gopls.apply_fix` that `golang::codeaction::fixes`
//! builds are resolved; the other commands and fixes, and code actions
//! with more than a title, a kind and `data`, are refused by name.

use std::io::Write;

use jsonrpc::{Reply, ResponseError};
use lsptypes::{TypeId, Value};
use protocol::Range;

use super::checking;
use super::codeaction;
use super::location;
use super::lookup::{self, Read};
use super::overlay::Overlay;
use super::rename::written::{Changes, written_changes};
use super::server::Server;
use super::sync;
use crate::golang::File;
use crate::golang::codeaction::Typed;
use crate::golang::codeaction::fixes::{self, Fixed, Fixer};
use crate::kind::Kind;

/// gopls's `protocol.Command`, read from the `data` of a code action.
struct Command<'t> {
    /// What the editor shows.
    title: &'t str,
    /// What the editor shows when the pointer rests on it.
    tooltip: &'t str,
    /// The name of the command.
    name: &'t str,
    /// The JSON text of each argument.
    arguments: Vec<&'t [u8]>,
}

/// gopls's `ApplyFixArgs`.
struct FixArgs<'t> {
    /// The name of the fix.
    fix: &'t str,
    /// The file.
    uri: &'t str,
    /// The selection.
    range: Range,
    /// Whether the edits are answered, not sent to the editor.
    resolve: bool,
}

/// The refusal of a resolution of `what`.
fn refused(what: &str) -> ResponseError<'static> {
    let message = format!("rgopls: resolving code actions {what} is not built yet");
    ResponseError::new(0, message)
}

/// What a resolution gives the code action.
enum Resolved {
    /// The edits of a workspace, as JSON.
    Edit(String),
    /// The command it carried, since running it failed.
    Command,
    /// Nothing more.
    Nothing,
}

/// The answer to `codeAction/resolve` with the parameters `params`.
pub fn resolved<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let field = |name: &str| params?.field(name);
    let set = |name: &str| field(name).and_then(Value::pointee).is_some();
    let listed = |name: &str| field(name).is_some_and(|list| list.items().len() > 0);
    if listed("diagnostics") || listed("tags") || set("disabled") || set("edit") || set("command") {
        return Err(refused("with more than a title, a kind and data"));
    }
    let data = field("data").and_then(Value::raw).unwrap_or_default();
    let tree = match TypeId::named("Data.Command").map(|kind| lsptypes::decode(kind, data)) {
        Some(Ok(tree)) => tree,
        Some(Err(failure)) => return Err(ResponseError::new(0, failure.to_string())),
        None => return Err(refused("whose data cannot be read")),
    };
    let command = command_of(tree.root());
    let resolved = if command.name.is_empty() {
        Resolved::Nothing
    } else {
        dispatched(server, &command)?
    };
    let mut out = String::from("{\"title\":");
    json::write_str(&mut out, field("title").map_or("", Value::text));
    let kind = field("kind").map_or("", Value::text);
    if !kind.is_empty() {
        out.push_str(",\"kind\":");
        json::write_str(&mut out, kind);
    }
    if field("isPreferred").is_some_and(Value::bool) {
        out.push_str(",\"isPreferred\":true");
    }
    match resolved {
        Resolved::Edit(edit) => {
            out.push_str(",\"edit\":");
            out.push_str(&edit);
        }
        Resolved::Command => {
            out.push_str(",\"command\":");
            write_command(&mut out, &command);
        }
        Resolved::Nothing => {}
    }
    out.push('}');
    Ok(out)
}

/// The command that `value`, a decoded `protocol.Command`, is.
fn command_of<'t>(value: Value<'t, '_>) -> Command<'t> {
    let text = |name: &str| value.field(name).map_or("", Value::text);
    let arguments = value.field("arguments").into_iter().flat_map(Value::items);
    Command {
        title: text("title"),
        tooltip: text("tooltip"),
        name: text("command"),
        arguments: arguments.map(|raw| raw.raw().unwrap_or(b"null")).collect(),
    }
}

/// Writes `command` as gopls writes a `protocol.Command`.
fn write_command(out: &mut String, command: &Command<'_>) {
    out.push_str("{\"title\":");
    json::write_str(out, command.title);
    if !command.tooltip.is_empty() {
        out.push_str(",\"tooltip\":");
        json::write_str(out, command.tooltip);
    }
    out.push_str(",\"command\":");
    json::write_str(out, command.name);
    if !command.arguments.is_empty() {
        out.push_str(",\"arguments\":[");
        for (at, argument) in command.arguments.iter().enumerate() {
            if at > 0 {
                out.push(',');
            }
            json::write_compact(out, argument);
        }
        out.push(']');
    }
    out.push('}');
}

/// What running `command` gives: gopls's `command.Dispatch` with the
/// handler of the server.
fn dispatched<W: Write + Send>(
    server: &mut Server<W>,
    command: &Command<'_>,
) -> Result<Resolved, ResponseError<'static>> {
    if command.name != "gopls.apply_fix" {
        if super::capabilities::COMMANDS.contains(&command.name) {
            return Err(refused(&format!("with the command {}", command.name)));
        }
        return Ok(Resolved::Command);
    }
    let [argument] = command.arguments.as_slice() else {
        return Ok(Resolved::Command);
    };
    let decoded = TypeId::named("Args.ApplyFix").map(|kind| lsptypes::decode(kind, argument));
    let Some(Ok(tree)) = decoded else {
        return Ok(Resolved::Command);
    };
    let value = tree.root();
    let field = |name: &str| value.field(name);
    let location = field("Location");
    let args = FixArgs {
        fix: field("Fix").map_or("", Value::text),
        uri: location
            .and_then(|location| location.field("uri"))
            .map_or("", Value::text),
        range: sync::range(location.and_then(|location| location.field("range"))),
        resolve: field("ResolveEdits").is_some_and(Value::bool),
    };
    if !args.resolve {
        return Err(refused("whose edits the server applies"));
    }
    applied(server, &args)
}

/// The edits of the fix `args` names: gopls's `ApplyFix`.
fn applied<W: Write + Send>(
    server: &mut Server<W>,
    args: &FixArgs<'_>,
) -> Result<Resolved, ResponseError<'static>> {
    let Ok(place) = lookup::asked(server, args.uri) else {
        return Ok(Resolved::Command);
    };
    let fixer = fixes::fixer(args.fix);
    if fixer == Fixer::Unknown {
        return Ok(Resolved::Command);
    }
    if lookup::kind_of(server, place, args.uri) != Some(Kind::Go) {
        return Ok(Resolved::Command);
    }
    // gopls finds the package of the file before it runs any fixer, so
    // an unbuilt one is refused after the loads that takes.
    let held = match checking::held(server, place, args.uri) {
        Ok(held) => held,
        Err(error) if error.message.starts_with("rgopls:") => return Err(error),
        Err(_) => return Ok(Resolved::Command),
    };
    if fixer == Fixer::Unbuilt {
        return Err(refused(&format!("with the fix {}", args.fix)));
    }
    let server = &*server;
    let (Some(view), Some(info)) = (server.views.get(place), held.info()) else {
        return Err(ResponseError::new(0, checking::UNCHECKED.to_owned()));
    };
    let typed = Typed {
        info,
        store: view.typed.store(),
        pkg: held.pkg(),
        package: held.package(),
        flawed: codeaction::flawed(server, &held),
    };
    let edits_of = |file: &File| {
        let span = file.positions(args.range).ok()?;
        let made = match fixes::fixed(args.fix, file, typed, span) {
            Ok(Fixed::Edits(edits)) => edits,
            Ok(Fixed::Failed(_)) => return Some(Ok(None)),
            Err(unbuilt) => return Some(Err(unbuilt)),
        };
        let lines = server.session.overlay(args.uri).map(Overlay::lines);
        let mapper = location::mapper(file.given(), lines);
        let ranges = made.into_iter().map(|edit| {
            let range = mapper.offset_range(edit.start.offset(), edit.end.offset());
            range.ok().map(|range| (range, edit.new))
        });
        Some(Ok(ranges.collect::<Option<Vec<_>>>()))
    };
    let edits = match lookup::parse_go(server, args.uri, edits_of) {
        Read::Go(Some(Ok(Some(edits)))) => edits,
        Read::Go(Some(Err(unbuilt))) => {
            return Err(refused(&format!(
                "with the fix {} on {}",
                args.fix, unbuilt.0
            )));
        }
        Read::Go(_) | Read::Other(_) | Read::Unread(_) => return Ok(Resolved::Command),
    };
    let mut changes = Changes::new();
    if !edits.is_empty() {
        changes.insert(args.uri.to_owned(), edits);
    }
    Ok(Resolved::Edit(written_changes(server, &changes, &[])))
}
