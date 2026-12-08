//! What a `$/cancelRequest` names, read as gopls's
//! `protocol.CancelHandler` reads it.
//!
//! gopls decodes the parameters into a struct with one field, `id`, of
//! any kind. A number there is a float, so an id is the float without
//! its fraction, and a string is an id as it is. Everything else is
//! refused with an error that prints the value with Go's `%v`.

use json::{Number, Value};
use lsptypes::gofmt::{self, Verb};
use lsptypes::{Tree, TypeId};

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
    let Some(kind) = TypeId::named("CancelParams") else {
        return Err("no type CancelParams".to_owned());
    };
    let decoded = lsptypes::decode(kind, params).map_err(|failure| failure.to_string())?;
    let id = id_of(&decoded).and_then(|text| json::parse(text).ok());
    match id {
        Some(Value::Number(number)) => Ok(Id::number(truncated(number))),
        Some(Value::String(name)) => Ok(Id::name(name)),
        None | Some(Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_)) => {
            let shown = gofmt::format(Verb::Plain, id.as_ref());
            Err(format!("request ID {shown} malformed"))
        }
    }
}

/// The JSON text of the `id` of decoded `CancelParams`, or nothing when
/// it is nil.
fn id_of<'a>(decoded: &Tree<'a>) -> Option<&'a [u8]> {
    decoded.root().field("id")?.raw()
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
