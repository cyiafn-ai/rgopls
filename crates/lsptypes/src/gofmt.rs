//! Go's `fmt` verbs for a value that `encoding/json` decoded into an
//! `any`, where a number is a `float64`. gopls's errors show such
//! values.

use std::collections::BTreeMap;

use gosyntax::literal::quote;
use json::Value;

/// A verb of Go's `fmt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    /// `%v`: a string as it is.
    Plain,
    /// `%q`: a string quoted. Every other scalar is shown with its
    /// type, as a value the verb does not fit.
    Quoted,
    /// `%s`: a string as it is, and every other scalar with its type.
    Text,
}

impl Verb {
    /// The letter of the verb when Go names it beside a value it does
    /// not fit. `%v` fits every value.
    const fn misfit(self) -> Option<&'static str> {
        match self {
            Self::Plain => None,
            Self::Quoted => Some("%!q("),
            Self::Text => Some("%!s("),
        }
    }
}

/// `value` as Go's `fmt` writes it with `verb`. Nothing, and `null`,
/// are a nil `any`.
#[must_use]
pub fn format(verb: Verb, value: Option<&Value<'_>>) -> String {
    let mut out = String::new();
    match (verb, value) {
        // Go wraps a nil that is not inside a slice or a map.
        (Verb::Quoted, None | Some(Value::Null)) => out.push_str("%!q(<nil>)"),
        (Verb::Text, None | Some(Value::Null)) => out.push_str("%!s(<nil>)"),
        (_, value) => append(&mut out, verb, value.unwrap_or(&Value::Null)),
    }
    out
}

/// Appends `value` as `verb` writes it inside a slice or a map.
fn append(out: &mut String, verb: Verb, value: &Value<'_>) {
    let text = |out: &mut String, text: &str| match verb {
        Verb::Plain | Verb::Text => out.push_str(text),
        Verb::Quoted => out.push_str(&quote(text)),
    };
    let (open, close) = verb.misfit().map_or(("", ""), |open| (open, ")"));
    match value {
        Value::Null => out.push_str("<nil>"),
        Value::Bool(truth) => {
            out.push_str(open);
            out.push_str(if open.is_empty() { "" } else { "bool=" });
            out.push_str(if *truth { "true" } else { "false" });
            out.push_str(close);
        }
        Value::Number(number) => {
            out.push_str(open);
            out.push_str(if open.is_empty() { "" } else { "float64=" });
            float_into(out, number.as_f64());
            out.push_str(close);
        }
        Value::String(string) => text(out, string),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                out.push_str(if index > 0 { " " } else { "" });
                append(out, verb, item);
            }
            out.push(']');
        }
        Value::Object(object) => {
            // Go prints a map in the order of its keys, and of a key
            // that came twice the map has the last value.
            let sorted: BTreeMap<&str, &Value<'_>> = object.iter().collect();
            out.push_str("map[");
            for (index, (key, item)) in sorted.into_iter().enumerate() {
                out.push_str(if index > 0 { " " } else { "" });
                text(out, key);
                out.push(':');
                append(out, verb, item);
            }
            out.push(']');
        }
    }
}

/// Appends `float` as Go's `%v` writes a `float64`: the shortest digits
/// that read back to it, with an exponent of two digits at least below
/// 1e-4 and from 1e6.
fn float_into(out: &mut String, float: f64) {
    let text = format!("{float:e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    if (-4..6).contains(&power) {
        out.push_str(&float.to_string());
    } else {
        let sign = if power < 0 { "e-" } else { "e+" };
        let power = power.unsigned_abs();
        out.push_str(digits);
        out.push_str(sign);
        if power < 10 {
            out.push('0');
        }
        out.push_str(&power.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::{Verb, format};

    /// `text`, which is JSON, as `verb` writes it.
    fn written(verb: Verb, text: &str) -> String {
        format(verb, json::parse(text.as_bytes()).ok().as_ref())
    }

    #[test]
    fn a_verb_names_the_type_of_a_value_it_does_not_fit() {
        // What gopls v0.24.0 shows for a `linksInHover` set so.
        let mixed = r#"[1,"a",null,true,{"k":[]}]"#;
        let as_text = "[%!s(float64=1) a <nil> %!s(bool=true) map[k:[]]]";
        assert_eq!(written(Verb::Text, mixed), as_text);
        assert_eq!(written(Verb::Text, "null"), "%!s(<nil>)");
        assert_eq!(written(Verb::Text, "1.5"), "%!s(float64=1.5)");
        assert_eq!(written(Verb::Text, r#""a b""#), "a b");
        assert_eq!(
            written(Verb::Text, r#"{"b":"x","a":null}"#),
            "map[a:<nil> b:x]"
        );
        let as_quoted = r#"[%!q(float64=1) "a" <nil> %!q(bool=true) map["k":[]]]"#;
        assert_eq!(written(Verb::Quoted, mixed), as_quoted);
        assert_eq!(written(Verb::Quoted, "null"), "%!q(<nil>)");
        assert_eq!(written(Verb::Plain, mixed), "[1 a <nil> true map[k:[]]]");
        assert_eq!(written(Verb::Plain, "null"), "<nil>");
    }
}
