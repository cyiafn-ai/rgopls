//! Positions, ranges and locations as the Language Server Protocol writes
//! them in JSON.

use json::Value;
use protocol::{Location, Position, Range, TextEdit};

/// `{"line", "character"}`.
pub fn position(at: Position) -> Value<'static> {
    Value::from([("line", at.line.into()), ("character", at.character.into())])
}

/// `{"start", "end"}`.
pub fn range(range: Range) -> Value<'static> {
    Value::from([
        ("start", position(range.start)),
        ("end", position(range.end)),
    ])
}

/// `{"uri"}`: a text document identifier.
pub fn document(uri: &str) -> Value<'static> {
    Value::from([("uri", uri.to_owned().into())])
}

/// The position a JSON value holds.
pub fn position_of(value: &Value<'_>) -> Option<Position> {
    let number = |key| u32::try_from(value.get(key)?.as_i64()?).ok();
    Some(Position {
        line: number("line")?,
        character: number("character")?,
    })
}

/// The range a JSON value holds.
pub fn range_of(value: &Value<'_>) -> Option<Range> {
    Some(Range {
        start: position_of(value.get("start")?)?,
        end: position_of(value.get("end")?)?,
    })
}

/// The location a JSON value holds: `{"uri", "range"}`.
pub fn location_of(value: &Value<'_>) -> Option<Location> {
    Some(Location {
        uri: value.get("uri")?.as_str()?.to_owned(),
        range: range_of(value.get("range")?)?,
    })
}

/// The text edits a JSON value holds: an array of `{"range", "newText"}`.
pub fn text_edits<'v>(value: &'v Value<'_>) -> Vec<TextEdit<'v>> {
    let edits = value.as_array().unwrap_or_default();
    let edit = |edit: &'v Value<'_>| {
        Some(TextEdit {
            range: range_of(edit.get("range")?)?,
            new_text: edit.get("newText")?.as_str()?,
        })
    };
    edits.iter().filter_map(edit).collect()
}

/// The text a JSON object has under `key`, which is empty without one.
pub fn text<'v>(value: &'v Value<'_>, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// What a JSON object has under `key`, unless that is `null`: what Go
/// reads into a pointer that is not nil.
pub fn member<'v, 'a>(value: &'v Value<'a>, key: &str) -> Option<&'v Value<'a>> {
    value.get(key).filter(|member| !member.is_null())
}

/// Whether Go's `json` reads `value` into `go_type`, a struct or a map,
/// which it does with an object and with `null`. If not, what it says.
pub fn fit(value: &Value<'_>, go_type: &str) -> Result<(), String> {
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
