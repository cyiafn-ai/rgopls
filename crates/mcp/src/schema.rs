//! The arguments of a tool checked against its input schema, as the Go
//! SDK checks them with `github.com/google/jsonschema-go` v0.4.3: the
//! keywords gopls's schemas use, and the same words for each failure.

use json::{Number, Object, Value};

/// Why `arguments`, the JSON text of a call's arguments, do not fit
/// `schema`, in the SDK's words without its `validating "arguments": `.
/// No arguments, or `null`, are an empty object, as the SDK decodes them
/// into a map.
///
/// # Errors
///
/// The failure, when there is one.
pub fn check(arguments: &[u8], schema: &Value<'_>) -> Result<(), String> {
    let value = if arguments.is_empty() {
        Value::Object(Object::new())
    } else {
        match json::parse(arguments) {
            Ok(Value::Null) => Value::Object(Object::new()),
            Ok(object @ Value::Object(_)) => object,
            Ok(_) | Err(_) => {
                let text = gosyntax::literal::quote(&String::from_utf8_lossy(arguments));
                return Err(format!(
                    "unmarshaling arguments: json: cannot unmarshal {text} into Go value of type map[string]interface {{}}"
                ));
            }
        }
    };
    validate(Some(&value), schema, "root")
}

/// Wraps the failure of checking against the schema at `place` as the
/// checker's `validating` does.
fn validate(value: Option<&Value<'_>>, schema: &Value<'_>, place: &str) -> Result<(), String> {
    checked(value, schema, place).map_err(|failure| format!("validating {place}: {failure}"))
}

/// Checks `value`, nothing for a JSON `null`, against the keywords of
/// `schema` in the checker's order: type, bounds, items, properties,
/// additional properties, required properties.
fn checked(value: Option<&Value<'_>>, schema: &Value<'_>, place: &str) -> Result<(), String> {
    type_of(value, schema)?;
    bounds(value, schema)?;
    if let (Some(Value::Array(items)), Some(each)) = (value, schema.get("items")) {
        let below = format!("{}/items", pointer(place));
        for item in items {
            validate(present(item), each, &below)?;
        }
    }
    let Some(Value::Object(object)) = value else {
        return Ok(());
    };
    let properties = schema.get("properties").and_then(as_object);
    let mut keys: Vec<&str> = object.iter().map(|(key, _)| key).collect();
    keys.sort_unstable();
    keys.dedup();
    if let Some(properties) = properties {
        for &key in &keys {
            if let (Some(inner), Some(given)) = (properties.get(key), object.get(key)) {
                let below = format!("{}/properties/{key}", pointer(place));
                validate(present(given), inner, &below)?;
            }
        }
    }
    if schema.get("additionalProperties") == Some(&Value::Bool(false)) {
        let known = |key: &&str| properties.is_some_and(|known| known.get(key).is_some());
        let extra: Vec<String> = keys
            .iter()
            .filter(|key| !known(key))
            .map(|key| gosyntax::literal::quote(key))
            .collect();
        if !extra.is_empty() {
            return Err(format!(
                "unexpected additional properties [{}]",
                extra.join(" ")
            ));
        }
    }
    let required = schema.get("required").and_then(Value::as_array);
    let missing: Vec<String> = required
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| object.get(name).is_none())
        .map(gosyntax::literal::quote)
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "required: missing properties: [{}]",
            missing.join(" ")
        ))
    }
}

/// The object of a value that is one.
const fn as_object<'v, 'a>(value: &'v Value<'a>) -> Option<&'v Object<'a>> {
    if let Value::Object(object) = value {
        Some(object)
    } else {
        None
    }
}

/// A value as the checker reaches it: a JSON `null` is no value.
const fn present<'v, 'a>(value: &'v Value<'a>) -> Option<&'v Value<'a>> {
    if matches!(value, Value::Null) {
        None
    } else {
        Some(value)
    }
}

/// The JSON pointer of the schema at `place`: the root has the empty one.
fn pointer(place: &str) -> &str {
    if place == "root" { "" } else { place }
}

/// Checks the keyword `type`.
fn type_of(value: Option<&Value<'_>>, schema: &Value<'_>) -> Result<(), String> {
    let got = kind(value);
    let fits = |want: &str| want == got || (got == "integer" && want == "number");
    let shown = || go_value(value);
    match schema.get("type") {
        Some(Value::String(want)) if !fits(want) => Err(format!(
            "type: {} has type {}, want {}",
            shown(),
            gosyntax::literal::quote(got),
            gosyntax::literal::quote(want)
        )),
        Some(Value::Array(wants)) if !wants.iter().filter_map(Value::as_str).any(fits) => {
            let wants: Vec<&str> = wants.iter().filter_map(Value::as_str).collect();
            Err(format!(
                "type: {} has type {}, want one of {}",
                shown(),
                gosyntax::literal::quote(got),
                gosyntax::literal::quote(&wants.join(", "))
            ))
        }
        Some(_) | None => Ok(()),
    }
}

/// Checks the keywords `minimum` and `maximum`. The checker words the
/// number as a fraction and the bound with six decimals.
fn bounds(value: Option<&Value<'_>>, schema: &Value<'_>) -> Result<(), String> {
    let Some(Value::Number(number)) = value else {
        return Ok(());
    };
    let given = number.as_f64();
    let fraction = || {
        number
            .as_i64()
            .map_or_else(|| given.to_string(), |int| format!("{int}/1"))
    };
    let bound = |name: &str| schema.get(name)?.as_f64();
    if let Some(least) = bound("minimum").filter(|least| given < *least) {
        return Err(format!("minimum: {} is less than {least:.6}", fraction()));
    }
    if let Some(most) = bound("maximum").filter(|most| given > *most) {
        return Err(format!("maximum: {} is greater than {most:.6}", fraction()));
    }
    Ok(())
}

/// The JSON type of a value as the checker names it. A number decodes
/// as a Go `float64`, which is an integer when it has no fraction.
fn kind(value: Option<&Value<'_>>) -> &'static str {
    match value {
        None | Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(number)) if number.as_f64().fract() == 0.0 => "integer",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    }
}

/// A decoded value as Go's `%v` prints it: maps with their keys sorted,
/// numbers as `float64`, and no value as an invalid `reflect.Value`.
fn go_value(value: Option<&Value<'_>>) -> String {
    let mut out = String::new();
    match value {
        None => out.push_str("<invalid reflect.Value>"),
        Some(value) => print(&mut out, value),
    }
    out
}

/// Appends `value` as Go's `%v` prints the `any` it decodes into.
fn print(out: &mut String, value: &Value<'_>) {
    match value {
        Value::Null => out.push_str("<nil>"),
        Value::Bool(truth) => out.push_str(if *truth { "true" } else { "false" }),
        Value::Number(number) => out.push_str(&go_float(*number)),
        Value::String(text) => out.push_str(text),
        Value::Array(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(' ');
                }
                print(out, item);
            }
            out.push(']');
        }
        Value::Object(object) => {
            let mut members: Vec<(&str, &Value<'_>)> = object.iter().collect();
            members.sort_by(|one, other| one.0.cmp(other.0));
            members.dedup_by(|one, other| one.0 == other.0);
            out.push_str("map[");
            for (at, (key, member)) in members.into_iter().enumerate() {
                if at > 0 {
                    out.push(' ');
                }
                out.push_str(key);
                out.push(':');
                print(out, member);
            }
            out.push(']');
        }
    }
}

/// A number as Go's `%v` prints a `float64`: the shortest digits, with
/// an exponent of at least two digits below 1e-4 and from 1e21 on.
fn go_float(number: Number) -> String {
    let float = number.as_f64();
    let scientific = format!("{float:e}");
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return scientific;
    };
    let Ok(exponent) = exponent.parse::<i32>() else {
        return scientific;
    };
    if (-4..21).contains(&exponent) {
        return float.to_string();
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{mantissa}e{sign}{:02}", exponent.unsigned_abs())
}
