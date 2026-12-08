//! What a tool answers a call with, as the Go SDK decodes it.

use gosyntax::literal::quote;
use json::Value;

/// One item of the content of a tool's result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    /// Text.
    Text(String),
    /// Anything else, as the name of the Go type the SDK decodes it to,
    /// such as `*mcp.ImageContent`.
    Other(&'static str),
}

/// The kinds of content besides text, each with the Go type it has in
/// the SDK. The first four may also be inside the result of a tool use.
const KINDS: [[&str; 2]; 6] = [
    ["image", "*mcp.ImageContent"],
    ["audio", "*mcp.AudioContent"],
    ["resource_link", "*mcp.ResourceLink"],
    ["resource", "*mcp.EmbeddedResource"],
    ["tool_use", "*mcp.ToolUseContent"],
    ["tool_result", "*mcp.ToolResultContent"],
];

/// How many of [`KINDS`] may be inside the result of a tool use.
const NESTABLE: usize = 4;

/// The error for JSON that is not of the kind the SDK's types take. The
/// SDK words it as `encoding/json` does, which is not copied.
const WRONG_KIND: &str = "the result is not JSON of the kind a tool answers with";

/// The member `key` of `item` as text: empty when there is none.
fn text<'a>(item: &'a Value<'_>, key: &str) -> Result<&'a str, String> {
    match item.get(key) {
        None | Some(Value::Null) => Ok(""),
        Some(value) => value.as_str().ok_or_else(|| WRONG_KIND.to_owned()),
    }
}

/// The items of the member `content` of `holder`: none when it has no
/// such member.
fn items<'a>(holder: &'a Value<'_>) -> Result<&'a [Value<'a>], String> {
    match holder.get("content") {
        None | Some(Value::Null) => Ok(&[]),
        Some(list) => list.as_array().ok_or_else(|| WRONG_KIND.to_owned()),
    }
}

/// Decodes one item. `nested` says that it is inside the result of a
/// tool use, where fewer kinds are allowed.
fn content(item: &Value<'_>, nested: bool) -> Result<Content, String> {
    if item.is_null() {
        return Err("nil content".to_owned());
    }
    if item.as_object().is_none() {
        return Err(WRONG_KIND.to_owned());
    }
    let kind = text(item, "type")?;
    let known = KINDS.iter().position(|[name, _]| *name == kind);
    if nested && kind != "text" && known.is_none_or(|index| index >= NESTABLE) {
        return Err(format!("invalid content type {}", quote(kind)));
    }
    if kind == "text" {
        return Ok(Content::Text(text(item, "text")?.to_owned()));
    }
    let Some([_, go_type]) = known.and_then(|index| KINDS.get(index)) else {
        return Err(format!("unrecognized content type {}", quote(kind)));
    };
    if kind == "tool_result" {
        for inner in items(item)? {
            let checked = content(inner, true);
            checked.map_err(|error| format!("tool_result nested content: {error}"))?;
        }
    }
    Ok(Content::Other(go_type))
}

/// The content of the result of a `tools/call`.
///
/// # Errors
///
/// What the SDK's decoder says of a result it refuses.
pub fn contents(result: &Value<'_>) -> Result<Vec<Content>, String> {
    if result.is_null() {
        return Ok(Vec::new());
    }
    if result.as_object().is_none() {
        return Err(WRONG_KIND.to_owned());
    }
    items(result)?
        .iter()
        .map(|item| content(item, false))
        .collect()
}
