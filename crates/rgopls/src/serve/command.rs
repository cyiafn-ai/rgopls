//! `workspace/executeCommand`, gopls's `server.ExecuteCommand`, and
//! `command/resolve`, its `server.ResolveCommand`.
//!
//! Of the commands only `gopls.apply_fix` with the fixes that
//! `golang::codeaction::fixes` builds runs, and `gopls.lsp` with the
//! method `command/resolve` of a command that asks the user nothing;
//! the others are refused by name.

use std::io::Write;

use jsonrpc::{Reply, ResponseError};
use lsptypes::{Failure, TypeId, Value};

use super::capabilities::COMMANDS;
use super::client::Refusal;
use super::fix::{self, Failed};
use super::progress::DONE;
use super::rename::written::written_changes;
use super::server::Server;
use super::table;

/// The commands that may ask the user questions before they run:
/// gopls's `interactiveCommands`.
const INTERACTIVE: [&str; 4] = [
    "gopls.dragon_slayer",
    "gopls.implement_interface",
    "gopls.modify_tags",
    "gopls.move_declaration",
];

/// The refusal of `what`.
fn refused(what: &str) -> ResponseError<'static> {
    ResponseError::new(0, format!("rgopls: {what} is not built yet"))
}

/// The answer to `workspace/executeCommand` with the parameters
/// `params`, or nothing once the connection is gone.
pub fn executed<W: Write + Send>(
    server: &mut Server<W>,
    params: Option<Value<'_, '_>>,
) -> Option<Reply> {
    let name = params
        .and_then(|params| params.field("command"))
        .map_or("", Value::text);
    // gopls tells of every command it runs where the settings ask for
    // all work, so that its tests can wait for them.
    let work = server.start(name, "Verbose: running command...")?;
    let reply = run(server, params, name)?;
    work.end(&server.link, DONE);
    Some(reply)
}

/// What the command `name` gives: gopls's `command.Dispatch`.
fn run<W: Write + Send>(
    server: &mut Server<W>,
    params: Option<Value<'_, '_>>,
    name: &str,
) -> Option<Reply> {
    if !COMMANDS.contains(&name) {
        let message = format!("{name} is not a supported command");
        return Some(Err(ResponseError::new(0, message)));
    }
    let arguments = params.and_then(|params| params.field("arguments"));
    let mut arguments: Vec<&[u8]> = arguments
        .into_iter()
        .flat_map(Value::items)
        .map(|argument| argument.raw().unwrap_or(b"null"))
        .collect();
    // An editor may say where it runs a command from in a last
    // argument, which gopls counts and drops.
    if arguments.last().is_some_and(|last| sourced(last)) {
        arguments.pop();
    }
    let argument = match arguments.as_slice() {
        [argument] => *argument,
        _ if name == "gopls.apply_fix" || name == "gopls.lsp" => {
            let message = format!(
                "DecodeArgs: expected 1 input arguments, got {} JSON arguments",
                arguments.len()
            );
            return Some(Err(ResponseError::new(0, message)));
        }
        _ => return Some(Err(refused(&format!("the command {name}")))),
    };
    match name {
        "gopls.apply_fix" => applied(server, argument),
        "gopls.lsp" => Some(dispatched(argument)),
        _ => Some(Err(refused(&format!("the command {name}")))),
    }
}

/// Whether the argument `last` names where the command was run from.
fn sourced(last: &[u8]) -> bool {
    let decoded = TypeId::named("Args.Source").map(|kind| lsptypes::decode(kind, last));
    let Some(Ok(tree)) = decoded else {
        return false;
    };
    let source = tree.root().field("source");
    !source.map_or("", Value::text).is_empty()
}

/// What `gopls.apply_fix` with the JSON text `argument` gives: the
/// edits where they are asked for, else nothing once the editor has
/// made them.
fn applied<W: Write + Send>(server: &mut Server<W>, argument: &[u8]) -> Option<Reply> {
    let args = match fix::args_of(argument) {
        Ok(args) => args,
        Err(error) => return Some(Err(ResponseError::new(0, error))),
    };
    let changes = match fix::edits(server, &args) {
        Ok(changes) => changes,
        Err(Failed::Worded(error) | Failed::Refused(error)) => return Some(Err(error)),
        Err(Failed::Unworded(what)) => {
            return Some(Err(refused(&format!("applying fixes {what}"))));
        }
        Err(Failed::Unbuilt(what)) => return Some(Err(refused(&format!("applying fixes {what}")))),
    };
    let edit = written_changes(server, &changes, &[]);
    if args.resolve {
        return Some(Ok(edit));
    }
    if changes.is_empty() {
        return Some(Ok("null".to_owned()));
    }
    // gopls calls the editor with a context that nothing cancels.
    let asked = server
        .link
        .ask_detached("workspace/applyEdit", &format!("{{\"edit\":{edit}}}"));
    let answer = match asked {
        Ok(answer) => answer,
        Err(Refusal::Gone) => return None,
        Err(refusal) => return Some(Err(refusal.into_error())),
    };
    let decoded = TypeId::named("Client.ApplyEdit").map(|kind| lsptypes::decode(kind, &answer));
    let tree = match decoded {
        Some(Ok(tree)) => tree,
        Some(Err(failure)) => {
            let message = format!("unmarshaling result: {failure}");
            return Some(Err(ResponseError::new(0, message)));
        }
        None => return Some(Err(refused("reading the answer to workspace/applyEdit"))),
    };
    let result = tree.root().pointee();
    let field = |name: &str| result?.field(name);
    if !field("applied").is_some_and(Value::bool) {
        let reason = field("failureReason").map_or("", Value::text);
        let message = format!("edits not applied because of {reason}");
        return Some(Err(ResponseError::new(0, message)));
    }
    Some(Ok("null".to_owned()))
}

/// What `gopls.lsp` with the JSON text `argument` gives: the answer of
/// the method it names, gopls's `protocol.ServerDispatchCall`.
fn dispatched(argument: &[u8]) -> Reply {
    let tree = match TypeId::named("Args.LSP").map(|kind| lsptypes::decode(kind, argument)) {
        Some(Ok(tree)) => tree,
        Some(Err(failure)) => return Err(ResponseError::new(0, failure.to_string())),
        None => return Err(refused("reading the arguments of gopls.lsp")),
    };
    let args = tree.root();
    let method = args.field("method").map_or("", Value::text);
    let param = args.field("param").and_then(Value::raw).unwrap_or_default();
    if table::method(method).is_none() {
        return Err(ResponseError::new(
            0,
            format!("method {method} does not exist"),
        ));
    }
    if method != "command/resolve" {
        return Err(refused(&format!("the method {method} inside gopls.lsp")));
    }
    let decoded = TypeId::named("ExecuteCommandParams").map(|kind| lsptypes::decode(kind, param));
    match decoded {
        Some(Ok(params)) => resolved(Some(params.root())),
        Some(Err(Failure::Error(text))) => Err(ResponseError::parse(&text)),
        Some(Err(Failure::Panic)) | None => Err(refused("command/resolve with such parameters")),
    }
}

/// The answer to `command/resolve` with the parameters `params`: the
/// command as it came, where it asks the user nothing.
pub fn resolved(params: Option<Value<'_, '_>>) -> Reply {
    let field = |name: &str| params?.field(name);
    let name = field("command").map_or("", Value::text);
    if INTERACTIVE.contains(&name) {
        return Err(refused(&format!(
            "resolving the command {name}, which asks the user"
        )));
    }
    let listed = |name: &str| field(name).is_some_and(|list| list.items().len() > 0);
    if listed("formFields") || listed("formAnswers") {
        return Err(refused("resolving a command with a form"));
    }
    if field("workDoneToken").is_some_and(|token| !token.is_nil()) {
        return Err(refused("resolving a command with a token of work"));
    }
    let mut out = String::from("{\"command\":");
    json::write_str(&mut out, name);
    let mut opened = false;
    for argument in field("arguments").into_iter().flat_map(Value::items) {
        out.push_str(if opened { "," } else { ",\"arguments\":[" });
        opened = true;
        json::write_compact(&mut out, argument.raw().unwrap_or(b"null"));
    }
    if opened {
        out.push(']');
    }
    out.push('}');
    Ok(out)
}
