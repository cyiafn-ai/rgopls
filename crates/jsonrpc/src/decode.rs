//! Reading a message, as Go's `DecodeMessage` reads one.
//!
//! Go decodes into a struct with one field per member, and the rules of
//! its `encoding/json` show through: member names match without regard to
//! case, a repeated member is read again over the first, `null` leaves a
//! field as it was or clears it, and the first value of a wrong kind is
//! the error that is reported.

use std::borrow::Cow;

use json::{Shape, Value};

use crate::fault::{DecodeError, Mismatch, Place};
use crate::id::Id;
use crate::message::{Call, Message, Notification, Response, ResponseError};

/// Reads the message that `body` holds.
///
/// The message borrows from `body`. Only a string with an escape in it is
/// copied.
///
/// # Errors
///
/// Returns why `body` is not a message, with the text of Go's error.
pub fn decode(body: &[u8]) -> Result<Message<'_>, DecodeError> {
    let mut wire = Wire::default();
    let mut first = Ok(());
    let shape = json::members(body, |name, text| {
        if first.is_ok() {
            first = wire.member(&name, text);
        }
    });
    match shape.map_err(DecodeError::Syntax)? {
        Shape::Object | Shape::Null => first?,
        found @ (Shape::Bool | Shape::Number | Shape::String | Shape::Array) => {
            return Err(mismatch(found, Place::MESSAGE, ""));
        }
    }
    let (method, params) = (wire.method, wire.params);
    Ok(match (wire.id, method.is_empty()) {
        (None, true) => return Err(DecodeError::Neither),
        (None, false) => Message::Notification(Notification { method, params }),
        (Some(id), false) => Message::Call(Call { id, method, params }),
        (Some(id), true) => Message::Response(Response {
            id,
            result: wire.result,
            error: wire.error,
        }),
    })
}

/// The members of a message that Go has a field for.
#[derive(Default)]
struct Wire<'a> {
    id: Option<Id<'a>>,
    method: Cow<'a, str>,
    params: &'a [u8],
    result: &'a [u8],
    error: Option<ResponseError<'a>>,
}

impl<'a> Wire<'a> {
    /// Reads the member `name`, whose value has the JSON text `text`.
    fn member(&mut self, name: &str, text: &'a [u8]) -> Result<(), DecodeError> {
        if is_name(name, "jsonrpc") {
            return version(text);
        } else if is_name(name, "id") {
            self.id = id(text)?;
        } else if is_name(name, "method") {
            if let Some(method) = string(text, Place::STRING, name)? {
                self.method = method;
            }
        } else if is_name(name, "params") {
            self.params = unless_null(text);
        } else if is_name(name, "result") {
            self.result = unless_null(text);
        } else if is_name(name, "error") {
            match shape(text) {
                Shape::Null => self.error = None,
                Shape::Object => fill(self.error.get_or_insert_default(), name, text)?,
                found @ (Shape::Bool | Shape::Number | Shape::String | Shape::Array) => {
                    return Err(mismatch(found, Place::ERROR, name));
                }
            }
        }
        Ok(())
    }
}

/// Reads the members of the error object that the member `outer` holds
/// over what `error` holds, so that a second `error` member adds to the
/// first, as in Go.
fn fill<'a>(error: &mut ResponseError<'a>, outer: &str, text: &'a [u8]) -> Result<(), DecodeError> {
    let mut first = Ok(());
    let scanned = json::members(text, |name, text| {
        if first.is_ok() {
            first = error_member(error, &Path { outer, name: &name }, text);
        }
    });
    scanned.map_err(DecodeError::Syntax)?;
    first
}

/// The names that lead to a member of the error object.
struct Path<'a> {
    /// The name of the member that holds the error object.
    outer: &'a str,
    name: &'a str,
}

/// Reads the member at `path` of an error object.
fn error_member<'a>(
    error: &mut ResponseError<'a>,
    path: &Path<'_>,
    text: &'a [u8],
) -> Result<(), DecodeError> {
    let written = || format!("{}.{}", path.outer, path.name);
    if is_name(path.name, "code") {
        error.code = code(text, error.code).map_err(|wrong| wrong.at(&written()))?;
    } else if is_name(path.name, "message") {
        if let Some(message) = string(text, Place::STRING, &written())? {
            error.message = message;
        }
    } else if is_name(path.name, "data") {
        error.data = Cow::Borrowed(unless_null(text));
    }
    Ok(())
}

/// The code of an error whose `code` member has the JSON text `text`: an
/// integer of 64 bits, or `current` for `null`, which leaves the field as
/// it was. The mismatch does not say yet where it is.
fn code(text: &[u8], current: i64) -> Result<i64, Mismatch> {
    let found = shape(text);
    let wrong = Mismatch::new(found, Place::CODE, "");
    match found {
        Shape::Null => Ok(current),
        Shape::Number => {
            let literal = str::from_utf8(text).unwrap_or_default();
            literal.parse().ok().ok_or_else(|| wrong.of_number(literal))
        }
        Shape::Bool | Shape::String | Shape::Array | Shape::Object => Err(wrong),
    }
}

/// Whether the member name `written` is the field `field`.
///
/// `field` is a lower-case ASCII word. Case does not count, and U+017F,
/// the long s, is an `s`. This is the `strings.EqualFold` that Go's
/// `encoding/json` matches a member to a field with. The only other
/// letter outside ASCII that folds to an ASCII one is U+212A, the kelvin
/// sign, so a field with a `k` cannot be asked for here.
#[must_use]
pub fn is_name(written: &str, field: &str) -> bool {
    let folded = || {
        written.chars().map(|ch| match ch {
            '\u{17f}' => 's',
            other => other.to_ascii_lowercase(),
        })
    };
    // Almost every message spells its members as the fields are spelled.
    written == field || folded().eq(field.chars())
}

/// The shape of the value with the JSON text `text`.
fn shape(text: &[u8]) -> Shape {
    let first = text.first().copied().unwrap_or_default();
    Shape::starting(first).unwrap_or(Shape::Null)
}

fn mismatch(found: Shape, place: Place, path: &str) -> DecodeError {
    Mismatch::new(found, place, path).into()
}

/// `text`, or nothing if it is `null`: Go clears a field for `null`.
fn unless_null(text: &[u8]) -> &[u8] {
    if shape(text) == Shape::Null {
        &[]
    } else {
        text
    }
}

/// The number with the text `text`, if it is written as an integer and
/// fits 64 bits. Go takes `-0` and no fraction or exponent, and so does
/// the parsing of the standard library.
fn integer(text: &[u8]) -> Option<i64> {
    str::from_utf8(text).ok()?.parse().ok()
}

/// The string with the JSON text `text`, or `None` for `null`, which
/// leaves a string field as it was. The members `path` lead to it.
fn string<'a>(
    text: &'a [u8],
    place: Place,
    path: &str,
) -> Result<Option<Cow<'a, str>>, DecodeError> {
    match json::parse(text) {
        Ok(Value::String(string)) => Ok(Some(string)),
        Ok(Value::Null) => Ok(None),
        _ => Err(mismatch(shape(text), place, path)),
    }
}

/// Reads the `jsonrpc` member, which must be the string `2.0`. Go reads
/// `null` as the empty string here, which is not that version.
fn version(text: &[u8]) -> Result<(), DecodeError> {
    let version = string(text, Place::TEXT, "")?.unwrap_or_default();
    if version == "2.0" {
        return Ok(());
    }
    Err(DecodeError::Version(version.into()))
}

/// Reads the `id` member: an integer, or else a string. `null` is no id.
fn id(text: &[u8]) -> Result<Option<Id<'_>>, DecodeError> {
    if let Some(number) = integer(text) {
        return Ok(Some(Id::number(number)));
    }
    Ok(string(text, Place::TEXT, "")?.map(Id::name))
}
