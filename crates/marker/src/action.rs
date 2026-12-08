//! Code actions: upstream's `resolveCodeAction` and `applyCodeAction`.
//! An error a marker may expect is a [`Halt::Error`] here.

use expect::Arg;
use gosyntax::literal::quote;
use json::{Object, Value};
use protocol::Location;

use crate::outcome::Halt;
use crate::run::{Mark, Run};
use crate::wire::{self, member, text};

/// Calls the server. An error it answers with is one a marker may expect.
fn call(run: &mut Run<'_>, method: &str, params: &Value<'_>) -> Result<Value<'static>, Halt> {
    run.call(method, params)?.map_err(Halt::Error)
}

/// The one code action of exactly `kind` that the server offers for the
/// range of `at`, with its edit if the editor asks for those: upstream's
/// `resolveCodeAction`. The server is asked for every kind, so that the
/// error can say what else there is.
pub fn resolve(
    run: &mut Run<'_>,
    at: &Location,
    kind: &str,
    diagnostic: Option<&Value<'_>>,
) -> Result<Value<'static>, Halt> {
    let diagnostics = diagnostic.map_or(Value::Null, |diagnostic| {
        vec![diagnostic.clone().into_owned()].into()
    });
    let context = Value::from([
        ("diagnostics", diagnostics),
        ("only", vec![Value::from("")].into()),
    ]);
    let params = Value::from([
        ("textDocument", wire::document(&at.uri)),
        ("range", wire::range(at.range)),
        ("context", context),
    ]);
    let actions = call(run, "textDocument/codeAction", &params)?;
    let actions = actions.as_array().unwrap_or_default();
    let mut candidates = actions.iter().filter(|action| text(action, "kind") == kind);
    let (Some(action), None) = (candidates.next(), candidates.next()) else {
        let count = actions.iter().filter(|action| text(action, "kind") == kind);
        let count = count.count();
        let found = actions.iter().map(|action| {
            let (title, kind) = (quote(text(action, "title")), text(action, "kind"));
            format!("\n\tfound {title} ({kind})")
        });
        let found: String = found.collect();
        return Err(Halt::Error(format!(
            "found {count} CodeActions of kind {kind} for this diagnostic, want 1{found}"
        )));
    };
    if member(action, "edit").is_some() || !run.editor.resolves_edits() {
        return Ok(action.clone());
    }
    call(run, "codeAction/resolve", action)
}

/// Asks the server what a command needs before it can run, as an editor
/// does that cannot send a method of its own: `command/resolve` inside
/// the command `gopls.lsp`.
fn resolve_command(run: &mut Run<'_>, command: &Value<'_>) -> Result<Value<'static>, Halt> {
    let param = command.clone().into_owned();
    let wrapped = Value::from([("method", "command/resolve".into()), ("param", param)]);
    let params = Value::from([
        ("command", "gopls.lsp".into()),
        ("arguments", vec![wrapped].into()),
    ]);
    let resolved = run.call("workspace/executeCommand", &params)?;
    let resolved =
        resolved.map_err(|error| Halt::Error(format!("server.ExecuteCommand failed: {error}")))?;
    fit(&resolved, "protocol.ExecuteCommandParams")
        .map_err(|error| Halt::Error(format!("failed to unmarshal resolved command: {error}")))?;
    if resolved.as_object().is_none() {
        // Upstream panics: it reads `null` as no command at all.
        return Err(Halt::Error(
            "the server resolved the command to null".to_owned(),
        ));
    }
    Ok(resolved)
}

/// Whether Go's `json` reads `value` into `go_type`, a struct or a map,
/// which it does with an object and with `null`. If not, what it says.
fn fit(value: &Value<'_>, go_type: &str) -> Result<(), String> {
    let kind = match value {
        Value::Null | Value::Object(_) => return Ok(()),
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
    };
    Err(format!(
        "json: cannot unmarshal {kind} into Go value of type {go_type}"
    ))
}

/// The answers that `written` holds, as Go reads JSON into a map: none
/// for `null`, and an error for what is no object.
fn read_answers(written: &str) -> Result<Option<Object<'_>>, String> {
    let value = json::parse(written.as_bytes()).map_err(|error| error.to_string())?;
    fit(&value, "map[string]interface {}")?;
    Ok(value.as_object().cloned())
}

/// The answers of the named argument `answers` to the questions of a
/// command, with `$WORKDIR` filled in.
fn answers(run: &mut Run<'_>, mark: &Mark<'_>) -> Option<Object<'static>> {
    let written = match mark.note.named_arg("answers")? {
        Arg::Str(written) => written,
        Arg::Nil | Arg::Bool(_) | Arg::Int(_) | Arg::Float(_) | Arg::Ident(_) | Arg::Regex(_) => {
            // Upstream panics.
            run.error(mark, "the answers have to be a string");
            return None;
        }
    };
    let parsed = match read_answers(written) {
        Ok(parsed) => parsed?,
        Err(error) => {
            let message = format!("fail to unmarshal arguments to map[string]any: {error}");
            run.error(mark, &message);
            return None;
        }
    };
    let root = protocol::uri_from_path(&run.workdir);
    let mut filled = Object::new();
    for (key, value) in parsed.iter() {
        let value = match value.as_str() {
            Some(text) => text
                .replace("file://$WORKDIR", &root)
                .replace("$WORKDIR", &run.workdir)
                .into(),
            None => value.clone().into_owned(),
        };
        filled.insert(key.to_owned(), value);
    }
    Some(filled)
}

/// The answer to each question of `fields`, as the command takes them
/// back.
fn fill(fields: &[Value<'_>], answers: Option<&Object<'_>>) -> Result<Value<'static>, Halt> {
    let mut filled = Vec::with_capacity(fields.len());
    for field in fields {
        let id = text(field, "id");
        let error = text(field, "error");
        if !error.is_empty() {
            let id = quote(id);
            return Err(Halt::Error(format!("form field {id} error: {error}")));
        }
        let Some(answer) = answers.and_then(|answers| answers.get(id)) else {
            let id = quote(id);
            return Err(Halt::Error(format!("missing answer for question {id}")));
        };
        filled.push(Value::from([
            ("id", id.to_owned().into()),
            ("value", answer.clone().into_owned()),
        ]));
    }
    Ok(filled.into())
}

/// Runs the command of a code action: asks what it needs, answers its
/// questions for up to five rounds, and executes it.
fn execute(run: &mut Run<'_>, mark: &Mark<'_>, command: &Value<'_>) -> Result<(), Halt> {
    let mut first = Object::new();
    first.insert("command", text(command, "command").to_owned().into());
    // Go leaves out a list that is empty.
    let arguments = command.get("arguments");
    let listed = |list: &&Value<'_>| list.as_array().is_some_and(|list| !list.is_empty());
    if let Some(arguments) = arguments.filter(listed) {
        first.insert("arguments", arguments.clone().into_owned());
    }
    let mut resolved = resolve_command(run, &first.into())?;
    let answers = answers(run, mark);
    for round in 0.. {
        let fields = resolved.get("formFields").and_then(Value::as_array);
        let fields = fields.unwrap_or_default();
        if fields.is_empty() {
            break;
        }
        if round == 5 {
            let name = quote(text(&resolved, "command"));
            return Err(Halt::Error(format!(
                "failed to resolve command {name} after 5 rounds"
            )));
        }
        let filled = fill(fields, answers.as_ref())?;
        if let Some(members) = resolved.as_object_mut() {
            members.insert("formAnswers", filled);
        }
        resolved = resolve_command(run, &resolved)?;
    }
    call(run, "workspace/executeCommand", &resolved).map(|_| ())
}

/// The document changes that a code action makes: those of its edit, or
/// else those the server asks the editor to make while its command runs.
/// Upstream's `applyCodeAction`.
pub fn apply(
    run: &mut Run<'_>,
    mark: &Mark<'_>,
    action: &Value<'_>,
) -> Result<Vec<Value<'static>>, Halt> {
    let (edit, command) = (member(action, "edit"), member(action, "command"));
    let (kind, title) = (text(action, "kind"), quote(text(action, "title")));
    if edit.is_none() && command.is_none() {
        return Err(Halt::Error(format!(
            "bad action: the server returned a CodeAction {title} with no Edit and no Command"
        )));
    }
    // Upstream's editor makes the changes a server asked for before this
    // point. This one only collects them, and gopls asks for none.
    run.editor.take_edits();
    let unexpected = |what: &str| {
        format!(
            "internal error: discarding unexpected CodeAction{{Kind={kind}, Title={title}}}.{what}"
        )
    };
    if let Some(edit) = edit {
        let by_file = edit.get("changes").and_then(Value::as_object);
        if by_file.is_some_and(|by_file| !by_file.is_empty()) {
            run.errors.push(unexpected("Edit.Changes"));
        }
        if let Some(changes) = member(edit, "documentChanges") {
            if command.is_some() {
                run.errors.push(unexpected("Command"));
            }
            let changes = changes.as_array().unwrap_or_default();
            return Ok(changes
                .iter()
                .map(|change| change.clone().into_owned())
                .collect());
        }
    }
    if let Some(command) = command {
        execute(run, mark, command)?;
        return Ok(run.editor.take_edits());
    }
    Ok(Vec::new())
}
