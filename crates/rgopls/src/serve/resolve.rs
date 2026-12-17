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

use super::fix::{self, Failed};
use super::rename::written::written_changes;
use super::server::Server;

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
    if listed("diagnostics") || listed("tags") || set("disabled") || set("edit") {
        return Err(refused(
            "with more than a title, a kind, a command and data",
        ));
    }
    let given = field("command").filter(|command| command.pointee().is_some());
    let given = given.map(command_of);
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
    // gopls sets the command only where running the one in `data`
    // fails, and keeps one the action came with otherwise.
    let kept = given.filter(|_| !matches!(resolved, Resolved::Command));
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
    if let Some(kept) = &kept {
        out.push_str(",\"command\":");
        write_command(&mut out, kept);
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
    let Ok(args) = fix::args_of(argument) else {
        return Ok(Resolved::Command);
    };
    if !args.resolve {
        return Err(refused("whose edits the server applies"));
    }
    match fix::edits(server, &args) {
        Ok(changes) => Ok(Resolved::Edit(written_changes(server, &changes, &[]))),
        Err(Failed::Worded(_) | Failed::Unworded(_)) => Ok(Resolved::Command),
        Err(Failed::Unbuilt(what)) => Err(refused(&what)),
        Err(Failed::Refused(error)) => Err(error),
    }
}
