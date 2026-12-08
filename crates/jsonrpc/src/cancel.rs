//! What a `$/cancelRequest` names, read as gopls's
//! `protocol.CancelHandler` reads it.
//!
//! gopls decodes the parameters into a struct with one field, `id`, of
//! any kind. A number there is a float, so an id is the float without
//! its fraction, and a string is an id as it is. Everything else is
//! refused with an error that prints the value with Go's `%v`.

use std::collections::BTreeMap;

use json::{Number, Shape, Value};

use crate::decode::is_name;
use crate::fault::{Mismatch, Place};
use crate::id::Id;

/// Up to here an integer is the float Go reads it as.
const EXACT: u64 = 1 << 53;

/// The id of the request that a `$/cancelRequest` with the parameters
/// `params` cancels.
///
/// # Errors
///
/// Returns the text of gopls's error when the parameters name none.
pub fn named(params: &[u8]) -> Result<Id<'_>, String> {
    let mut id = Value::Null;
    let mut beyond = None;
    let shape = json::members(params, |name, text| {
        if is_name(&name, "id") {
            id = json::parse(text).unwrap_or_default();
            beyond = beyond.take().or_else(|| out_of_range(&name, text, &id));
        }
    });
    if let Ok(found @ (Shape::Bool | Shape::Number | Shape::String | Shape::Array)) = shape {
        return Err(Mismatch::new(found, Place::CANCEL, "").to_string());
    }
    if let Some(beyond) = beyond {
        return Err(beyond);
    }
    match id {
        Value::Number(number) => Ok(Id::number(truncated(number))),
        Value::String(name) => Ok(Id::name(name)),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => {
            let mut shown = String::new();
            print(&mut shown, &id);
            Err(format!("request ID {shown} malformed"))
        }
    }
}

/// The integer that Go's `int64(float64)` makes of `number` on amd64:
/// the float without its fraction, or the least integer when that does
/// not fit. An integer beyond 2^53 is first rounded to a float, as Go
/// reads it.
fn truncated(number: Number) -> i64 {
    match number {
        Number::Int(int) if int.unsigned_abs() <= EXACT => int,
        // Formatting and parsing is the conversion that needs no cast.
        Number::Int(_) | Number::Float(_) => {
            let whole = number.as_f64().trunc();
            format!("{whole:.0}").parse().unwrap_or(i64::MIN)
        }
    }
}

/// Go's error for the first number in `value` that no float holds, if
/// there is one. `value` is the member `name`, and `text` is its JSON
/// text, where the number is found as it was written.
fn out_of_range(name: &str, text: &[u8], value: &Value<'_>) -> Option<String> {
    let mut way = Way::default();
    if !way.leads(value) {
        return None;
    }
    let number = infinite(text)?;
    let field = if way.by_index { "" } else { "Go struct field " };
    let steps = way.steps;
    Some(format!(
        "json: cannot unmarshal number {number} into {field}CancelParams.{name}{steps} of type float64"
    ))
}

/// The way into a value: the keys and indices, each behind a dot.
#[derive(Default)]
struct Way {
    steps: String,
    /// Whether the last step is an index. Go words the error by it.
    by_index: bool,
}

impl Way {
    /// Whether `value` holds a number that no float holds. The way leads
    /// to the first one then, and else it is as it was.
    fn leads(&mut self, value: &Value<'_>) -> bool {
        match value {
            Value::Number(Number::Float(float)) => float.is_infinite(),
            Value::Array(items) => {
                let mut items = items.iter().enumerate();
                items.any(|(index, item)| self.step(&index.to_string(), true, item))
            }
            Value::Object(object) => object.iter().any(|(key, item)| self.step(key, false, item)),
            Value::Null | Value::Bool(_) | Value::Number(Number::Int(_)) | Value::String(_) => {
                false
            }
        }
    }

    /// Whether the way leads on through the step `name` into `item`.
    fn step(&mut self, name: &str, by_index: bool, item: &Value<'_>) -> bool {
        let before = self.steps.len();
        self.steps.push('.');
        self.steps.push_str(name);
        self.by_index = by_index;
        let leads = self.leads(item);
        if !leads {
            self.steps.truncate(before);
        }
        leads
    }
}

/// The first number in the JSON text `text` that no float holds, as it
/// is written there.
fn infinite(text: &[u8]) -> Option<&str> {
    let mut rest = text;
    loop {
        let (&first, after) = rest.split_first()?;
        rest = match first {
            b'"' => after_string(after),
            b'-' | b'0'..=b'9' => {
                let digit =
                    |byte: &u8| matches!(byte, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E');
                let length = rest.iter().take_while(|&byte| digit(byte)).count();
                let (number, after) = rest.split_at_checked(length)?;
                let number = str::from_utf8(number).ok()?;
                if number.parse().is_ok_and(f64::is_infinite) {
                    return Some(number);
                }
                after
            }
            _ => after,
        };
    }
}

/// What follows the string that `rest` is inside of.
fn after_string(rest: &[u8]) -> &[u8] {
    let mut bytes = rest.iter();
    while let Some(&byte) = bytes.next() {
        match byte {
            b'"' => break,
            b'\\' => drop(bytes.next()),
            _ => {}
        }
    }
    bytes.as_slice()
}

/// Appends `value` as Go's `%v` writes what `encoding/json` decodes into
/// an `any`: `<nil>` for `null`, a string as it is, a list between
/// brackets, and a map with its keys in order.
fn print(out: &mut String, value: &Value<'_>) {
    match value {
        Value::Null => out.push_str("<nil>"),
        Value::Bool(truth) => out.push_str(if *truth { "true" } else { "false" }),
        Value::Number(number) => print_float(out, number.as_f64()),
        Value::String(text) => out.push_str(text),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(' ');
                }
                print(out, item);
            }
            out.push(']');
        }
        Value::Object(object) => {
            // The last of two members with one key counts, as in Go.
            let members: BTreeMap<&str, &Value<'_>> = object.iter().collect();
            out.push_str("map[");
            for (index, (key, item)) in members.into_iter().enumerate() {
                if index > 0 {
                    out.push(' ');
                }
                out.push_str(key);
                out.push(':');
                print(out, item);
            }
            out.push(']');
        }
    }
}

/// Appends `float` as Go's `%v` writes a `float64`: the shortest digits
/// that read back to it, with an exponent of two digits at least below
/// 1e-4 and from 1e6.
fn print_float(out: &mut String, float: f64) {
    let text = format!("{float:e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    if (-4..6).contains(&power) {
        out.push_str(&float.to_string());
    } else {
        let power = power.unsigned_abs();
        out.push_str(digits);
        out.push_str(if text.contains("e-") { "e-" } else { "e+" });
        if power < 10 {
            out.push('0');
        }
        out.push_str(&power.to_string());
    }
}
