//! The marker `mcptool`, which calls a tool the server offers over the
//! Model Context Protocol.

use std::time::Duration;

use json::{Object, Value};
use mcp::{Content, Session, SessionError};

use crate::args::Args;
use crate::golden;
use crate::named;
use crate::outcome::Halt;
use crate::run::{Mark, Run};
use crate::wire;

/// What a test writes for the working directory, in the arguments of a
/// tool and in expected output.
const WORKDIR: &str = "$WORKDIR";

/// How long the runner waits for the answer of a tool before it takes
/// in what the server has sent the editor meanwhile.
const PAUSE: Duration = Duration::from_millis(2);

/// `value` as Go has it after reading it into an `any`: every number is
/// a float, and of the members of an object that share a key the last
/// one is left.
fn as_any(value: &Value<'_>) -> Value<'static> {
    match value {
        Value::Number(number) => number.as_f64().into(),
        Value::Array(items) => items.iter().map(as_any).collect::<Vec<_>>().into(),
        Value::Object(members) => {
            let mut map = Object::new();
            for (key, value) in members.iter() {
                map.insert(key.to_owned(), as_any(value));
            }
            Value::Object(map)
        }
        Value::Null | Value::Bool(_) | Value::String(_) => value.clone().into_owned(),
    }
}

/// `value` as [`as_any`] has it, with the path `workdir` for each
/// `$WORKDIR` when it is text, and in each of its items that is text
/// when it is a list. Upstream looks no deeper.
fn rooted(value: &Value<'_>, workdir: &str) -> Value<'static> {
    let text = |value: &Value<'_>| {
        value.as_str().map_or_else(
            || as_any(value),
            |text| text.replace(WORKDIR, workdir).into(),
        )
    };
    value.as_array().map_or_else(
        || text(value),
        |items| items.iter().map(text).collect::<Vec<_>>().into(),
    )
}

/// The arguments of a tool that the note gives as the JSON text `raw`:
/// what Go reads into a `map[string]any`, with the working directory in
/// place.
fn arguments(raw: &str, workdir: &str) -> Result<Object<'static>, String> {
    let read = json::parse(raw.as_bytes()).map_err(|error| error.to_string());
    let read = read.and_then(|value| {
        wire::fit(&value, "map[string]interface {}")?;
        Ok(value)
    });
    let value =
        read.map_err(|error| format!("fail to unmarshal arguments to map[string]any: {error}"))?;
    let mut map = Object::new();
    // Nothing is read from `null`.
    for (key, value) in value.as_object().into_iter().flat_map(Object::iter) {
        map.insert(key.to_owned(), rooted(value, workdir));
    }
    Ok(map)
}

/// Calls `tool` and waits for what it answers. Meanwhile the editor
/// takes in what the server sends it and answers what the server asks,
/// which upstream's editor does on a thread of its own: a tool may wait
/// for such an answer.
fn call(
    run: &mut Run<'_>,
    session: &mut Session,
    tool: &str,
    arguments: &str,
) -> Result<Vec<Content>, Halt> {
    let failed = |error: SessionError| Halt::Error(format!("failed to call mcp tool: {error}"));
    let pending = session.begin_tool(tool, arguments).map_err(failed)?;
    loop {
        if let Some(contents) = session.poll_tool(&pending, PAUSE).map_err(failed)? {
            return Ok(contents);
        }
        run.editor.attend()?;
    }
}

/// Calls `tool` in `session` with the arguments of the note, the JSON
/// text `raw` and the place it may name, and checks the text the tool
/// answers with.
fn check<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    session: &mut Session,
    [tool, raw]: [&str; 2],
) -> Result<(), Halt> {
    let mut arguments = arguments(raw, &run.workdir).map_err(Halt::Error)?;
    if let Some(place) = named::place(run, mark, "location") {
        let place = [
            ("uri", place.uri.into()),
            ("range", wire::range(place.range)),
        ];
        arguments.insert("location", Value::from(place));
    }
    let arguments = json::to_string(&Value::Object(arguments));
    let contents = call(run, session, tool, &arguments)?;
    let mut got = String::new();
    for (index, content) in contents.iter().enumerate() {
        match content {
            Content::Text(text) => got.push_str(text),
            Content::Other(kind) => run.error(
                mark,
                &format!("unsupported return content[{index}] type: {kind}"),
            ),
        }
    }
    if !got.ends_with('\n') {
        got.push('\n');
    }
    let got = got.replace(&run.workdir, WORKDIR);
    let output = named::ident(run, mark, "output");
    run.goldens.name(output);
    // Upstream compares with nothing when the archive lacks the output.
    let want = golden::get(run, output, "", got.as_bytes()).unwrap_or_default();
    if want != got.as_bytes() {
        let want = String::from_utf8_lossy(want);
        run.error(
            mark,
            &format!("unexpected mcp tools call {tool} return: diff:\ngot:\n{got}\nwant:\n{want}"),
        );
    }
    Ok(())
}

/// `@mcptool(tool, arguments, location=place, output=golden)` calls a
/// tool with the arguments, a JSON object as text, and the place when
/// one is given, and checks the text it answers with. A test without
/// the flag `-mcp` has no session with the tools.
pub fn mcptool<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let tool = args.text(run)?;
    let raw = args.text(run)?;
    args.end()?;
    let Some(mut session) = run.tools.take() else {
        return Err(Halt::Error("mcp not enabled: add -mcp".to_owned()));
    };
    let done = check(run, mark, &mut session, [tool, raw]);
    run.tools = Some(session);
    done
}

#[cfg(test)]
mod tests {
    use json::Value;

    use super::arguments;

    /// What a tool gets for the arguments `raw` in the directory `/w`,
    /// as JSON, or why it gets none.
    fn sent(raw: &str) -> String {
        arguments(raw, "/w").map_or_else(|error| error, |map| json::to_string(&Value::Object(map)))
    }

    #[test]
    fn the_arguments_of_a_tool_are_what_go_reads_into_a_map() {
        let cases = [
            ["null", "{}"],
            [" {} ", "{}"],
            // Numbers are floats, and a float is written as Go writes it.
            [
                r#"{"a":1,"b":[2.0,{"c":1e2}],"d":9007199254740993,"e":-0.5}"#,
                r#"{"a":1,"b":[2,{"c":100}],"d":9007199254740992,"e":-0.5}"#,
            ],
            // However deep they are.
            [
                r#"{"a":{"b":{"c":9007199254740993}},"d":[[1,9007199254740993]]}"#,
                r#"{"a":{"b":{"c":9007199254740992}},"d":[[1,9007199254740992]]}"#,
            ],
            // Of two members with one key the last is left, where the
            // first was.
            [
                r#"{"a":1,"b":{"c":1,"c":2},"a":"x"}"#,
                r#"{"a":"x","b":{"c":2}}"#,
            ],
            // The working directory, in text and in the text of a list,
            // and no deeper.
            [
                r#"{"a":"$WORKDIR/x $WORKDIR","b":["$WORKDIR",1,["$WORKDIR"],{"c":"$WORKDIR"}],"d":{"e":"$WORKDIR"},"$WORKDIR":true,"f":null}"#,
                r#"{"a":"/w/x /w","b":["/w",1,["$WORKDIR"],{"c":"$WORKDIR"}],"d":{"e":"$WORKDIR"},"$WORKDIR":true,"f":null}"#,
            ],
            [
                "[1]",
                "fail to unmarshal arguments to map[string]any: json: cannot unmarshal array into Go value of type map[string]interface {}",
            ],
            [
                "{",
                "fail to unmarshal arguments to map[string]any: unexpected end of JSON input",
            ],
        ];
        for [raw, want] in cases {
            assert_eq!(sent(raw), want, "{raw}");
        }
    }
}
