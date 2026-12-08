//! Reading the value of a setting as gopls does, which is strict about
//! types, and refusing it in gopls's words. A refusal is the text of
//! gopls's error.

use gosyntax::literal::quote;
use json::{Object, Value};
use lsptypes::gofmt::{self, Verb};

use crate::duration;

/// The type Go decodes `value` into when nothing says what it is: what
/// `%T` prints in gopls's errors.
pub(super) const fn go_type(value: &Value<'_>) -> &'static str {
    match value {
        Value::Null => "<nil>",
        Value::Bool(_) => "bool",
        Value::Number(_) => "float64",
        Value::String(_) => "string",
        Value::Array(_) => "[]interface {}",
        Value::Object(_) => "map[string]interface {}",
    }
}

/// The refusal of a value of the wrong type, where `wanted` says which
/// would do.
pub(super) fn wrong_type(value: &Value<'_>, wanted: &str) -> String {
    format!("invalid type {} (want {wanted})", go_type(value))
}

/// The members of `object` as Go has them once it has decoded it into
/// a map: each name once, with the last value written for it.
///
/// Go walks a map in an order it picks anew each time, and what gopls
/// does with two wrong members, or with two spellings of one name,
/// depends on it. Here the order is always that of the text, by where
/// a name comes first. That is one of the orders Go picks.
pub(super) fn members<'v, 'a>(
    object: &'v Object<'a>,
) -> impl Iterator<Item = (&'v str, &'v Value<'a>)> {
    let first = |&(index, name): &(usize, &str)| {
        let mut before = object.iter().take(index);
        before.all(|(earlier, _)| earlier != name)
    };
    let names = object.iter().map(|(name, _)| name).enumerate();
    names
        .filter(first)
        .filter_map(|(_, name)| Some((name, object.get(name)?)))
}

/// The bool in `value`.
pub(super) fn flag(value: &Value<'_>) -> Result<bool, String> {
    let Value::Bool(flag) = value else {
        return Err(wrong_type(value, "bool"));
    };
    Ok(*flag)
}

/// The string in `value`.
pub(super) fn text<'v>(value: &'v Value<'_>) -> Result<&'v str, String> {
    let Value::String(text) = value else {
        return Err(wrong_type(value, "string"));
    };
    Ok(text)
}

/// The strings in the array `value`.
pub(super) fn list(value: &Value<'_>) -> Result<Vec<String>, String> {
    let Value::Array(items) = value else {
        return Err(wrong_type(value, "JSON array of string"));
    };
    let strings = items.iter().map(|item| {
        let Value::String(text) = item else {
            let found = go_type(item);
            return Err(format!("invalid array element type {found} (want string)"));
        };
        Ok(text.to_string())
    });
    strings.collect()
}

/// The one of `words` that the string in `value` is, whatever its
/// case, as Go's `strings.EqualFold` compares.
pub(super) fn choice(value: &Value<'_>, words: &[&'static str]) -> Result<&'static str, String> {
    word(text(value)?, words)
}

/// The one of `words` that `given` is, whatever its case.
pub(super) fn word(given: &str, words: &[&'static str]) -> Result<&'static str, String> {
    let found = words.iter().find(|word| json::is_field(given, word));
    found
        .copied()
        .ok_or_else(|| format!("invalid option {} for enum", quote(given)))
}

/// The nanoseconds of the length of time that the string in `value`
/// writes.
pub(super) fn span(value: &Value<'_>) -> Result<i64, String> {
    let written = text(value)?;
    duration::parse(written).map_err(|refusal| refusal.message(written))
}

/// The whole number in `value`. Go has decoded it into a `float64`, so
/// a number is whole when that is, and one from 2^63 does not fit.
pub(super) fn size(value: &Value<'_>) -> Result<i64, String> {
    let Value::Number(number) = value else {
        return Err(wrong_type(value, "int64"));
    };
    let float = number.as_f64();
    let refuse = |why: &str| {
        let shown = gofmt::format(Verb::Plain, Some(value));
        format!("invalid value {shown} ({why})")
    };
    if float.fract() != 0.0 {
        return Err(refuse("want integer"));
    }
    // The digits of a float that is whole are exact, and reading them
    // back is the conversion that needs no cast.
    let digits = format!("{float:.0}");
    let size = digits.parse().ok();
    size.ok_or_else(|| refuse("not representable as int64"))
}

/// A name and whether it is on.
pub(super) type Switch<'v> = (&'v str, bool);

/// The members of the object `value`, which are all bools, in the
/// order of [`members`].
pub(super) fn switches<'v>(value: &'v Value<'_>) -> Result<Vec<Switch<'v>>, String> {
    let Value::Object(object) = value else {
        return Err(wrong_type(value, "JSON object"));
    };
    let bools = members(object).map(|(name, value)| {
        let Value::Bool(on) = value else {
            let (found, name) = (go_type(value), quote(name));
            return Err(format!("invalid type {found} for object field {name}"));
        };
        Ok((name, *on))
    });
    bools.collect()
}
