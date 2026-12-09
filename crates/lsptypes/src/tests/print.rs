//! Writes a decoded value as the recorder in `tools/gofixtures` writes
//! the value Go decoded: two values are written the same exactly when
//! no Go code can tell them apart.

use gosyntax::literal::quote;
use json::{Object, Value as Json};

use crate::schema::Shape;
use crate::tree::Value;

/// Appends `value`.
pub fn print(out: &mut String, value: Value<'_, '_>) {
    match value.kind().shape() {
        Shape::Bool => out.push_str(if value.bool() { "true" } else { "false" }),
        Shape::Text | Shape::Uri => out.push_str(&quote(value.text())),
        // The recorder writes every time alike: only the text of one
        // is kept here.
        Shape::Time => out.push_str("time"),
        Shape::Int32 | Shape::Uint32 => out.push_str(&value.int().to_string()),
        Shape::Float64 => out.push_str(&json::to_string(&Json::from(value.float()))),
        Shape::Any | Shape::Raw => raw(out, value),
        Shape::Pointer(_) => match value.pointee() {
            Some(pointee) => {
                out.push('&');
                print(out, pointee);
            }
            None => out.push_str("nil"),
        },
        Shape::Slice(_) | Shape::Map(..) if value.is_nil() => out.push_str("nil"),
        Shape::Slice(_) => {
            out.push('[');
            for (index, item) in value.items().enumerate() {
                out.push_str(if index > 0 { "," } else { "" });
                print(out, item);
            }
            out.push(']');
        }
        Shape::Map(..) => {
            let mut entries: Vec<_> = value.entries().collect();
            entries.sort_by_key(|&(key, _)| key);
            out.push_str("map[");
            for (index, (key, item)) in entries.into_iter().enumerate() {
                out.push_str(if index > 0 { "," } else { "" });
                out.push_str(&quote(key));
                out.push(':');
                print(out, item);
            }
            out.push(']');
        }
        Shape::Struct(_) | Shape::Change(_) | Shape::Replace(_) => fields(out, value),
        Shape::Union(_) => match value.choice() {
            Some((alt, held)) => {
                out.push_str(&alt.to_string());
                out.push('(');
                print(out, held);
                out.push(')');
            }
            None => out.push_str("nil"),
        },
    }
}

/// Appends the fields of a struct that are not the zero value.
fn fields(out: &mut String, value: Value<'_, '_>) {
    out.push('{');
    let mut first = true;
    for (field, held) in value.fields().filter(|&(_, held)| !is_zero(held)) {
        out.push_str(if first { "" } else { "," });
        first = false;
        out.push_str(field.name);
        out.push(':');
        print(out, held);
    }
    out.push('}');
}

/// Appends an `any`, as the JSON Go writes for what it decoded, or a
/// `json.RawMessage`, as its bytes.
fn raw(out: &mut String, value: Value<'_, '_>) {
    let Some(text) = value.raw() else {
        out.push_str("nil");
        return;
    };
    if value.kind().shape() == Shape::Raw {
        out.push_str("raw(");
        out.push_str(&String::from_utf8_lossy(text));
    } else {
        out.push_str("any(");
        let decoded = json::parse(text).map(|parsed| as_go_holds(&parsed));
        out.push_str(&json::to_string(&decoded.unwrap_or_default()));
    }
    out.push(')');
}

/// `value` as Go holds it in an `any`: every number is a float, and an
/// object is a map, which has one value for a key and no order.
fn as_go_holds(value: &Json<'_>) -> Json<'static> {
    match value {
        Json::Number(number) => Json::from(number.as_f64()),
        Json::Array(items) => Json::from(items.iter().map(as_go_holds).collect::<Vec<_>>()),
        Json::Object(object) => {
            let mut map = Object::new();
            for (key, item) in object.iter() {
                map.insert(key.to_owned(), as_go_holds(item));
            }
            map.sort_keys();
            Json::from(map)
        }
        Json::Null | Json::Bool(_) | Json::String(_) => value.clone().into_owned(),
    }
}

/// Whether Go's `reflect.Value.IsZero` holds for `value`.
fn is_zero(value: Value<'_, '_>) -> bool {
    match value.kind().shape() {
        Shape::Bool => !value.bool(),
        Shape::Text | Shape::Uri | Shape::Time => value.text().is_empty(),
        Shape::Int32 | Shape::Uint32 => value.int() == 0,
        Shape::Float64 => value.float().abs().to_bits() == 0,
        Shape::Any
        | Shape::Raw
        | Shape::Pointer(_)
        | Shape::Slice(_)
        | Shape::Map(..)
        | Shape::Union(_) => value.is_nil(),
        Shape::Struct(_) | Shape::Change(_) | Shape::Replace(_) => {
            value.fields().all(|(_, held)| is_zero(held))
        }
    }
}
