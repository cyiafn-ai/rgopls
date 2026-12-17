//! The writer. Its output is what Go's `json.Marshal` and
//! `json.MarshalIndent` produce for the same value.

use crate::value::{Number, Object, Value};

/// Appends the compact form of `value` to `out`.
///
/// NaN and infinite numbers, which JSON cannot express and Go refuses to
/// marshal, are written as `null`. The writer recurses once per nesting
/// level, which [`crate::MAX_DEPTH`] bounds for parsed values.
pub fn write(out: &mut String, value: &Value<'_>) {
    Writer { out, indent: None }.value(value, 0);
}

/// Appends `value` to `out` laid out as `json.MarshalIndent` lays it out with
/// an empty prefix and `indent` per level.
pub fn write_pretty(out: &mut String, value: &Value<'_>, indent: &str) {
    let indent = Some(indent);
    Writer { out, indent }.value(value, 0);
}

/// The compact form of `value`.
#[must_use]
pub fn to_string(value: &Value<'_>) -> String {
    let mut out = String::new();
    write(&mut out, value);
    out
}

/// The indented form of `value`. See [`write_pretty`].
#[must_use]
pub fn to_string_pretty(value: &Value<'_>, indent: &str) -> String {
    let mut out = String::new();
    write_pretty(&mut out, value, indent);
    out
}

/// Appends `text` to `out` as one JSON string literal, escaped as Go escapes:
/// quotes, backslashes and control characters, and also `<`, `>`, `&`, U+2028
/// and U+2029.
pub fn write_str(out: &mut String, text: &str) {
    out.reserve(text.len() + 2);
    out.push('"');
    let bytes = text.as_bytes();
    let mut copied = 0;
    for (index, &byte) in bytes.iter().enumerate() {
        let Some(escape) = Escape::of(byte, bytes.get(index + 1..)) else {
            continue;
        };
        out.push_str(text.get(copied..index).unwrap_or_default());
        copied = index + escape.push(out, byte);
    }
    out.push_str(text.get(copied..).unwrap_or_default());
    out.push('"');
}

/// How one character is escaped.
#[derive(Clone, Copy)]
enum Escape {
    /// A backslash and this character.
    Short(char),
    /// `\u00XX` for the byte itself.
    Hex,
    /// U+2028 or U+2029, by its last hexadecimal digit.
    LineSeparator(char),
}

impl Escape {
    /// The escape that the character starting with `byte` needs, if any.
    /// `after` holds the bytes that follow it.
    fn of(byte: u8, after: Option<&[u8]>) -> Option<Self> {
        Some(match byte {
            b'"' => Self::Short('"'),
            b'\\' => Self::Short('\\'),
            0x08 => Self::Short('b'),
            0x0c => Self::Short('f'),
            b'\n' => Self::Short('n'),
            b'\r' => Self::Short('r'),
            b'\t' => Self::Short('t'),
            0x00..=0x1f | b'<' | b'>' | b'&' => Self::Hex,
            0xe2 => match after?.get(..2)? {
                [0x80, 0xa8] => Self::LineSeparator('8'),
                [0x80, 0xa9] => Self::LineSeparator('9'),
                _ => return None,
            },
            _ => return None,
        })
    }

    /// Appends the escape and returns how many input bytes it stands for.
    fn push(self, out: &mut String, byte: u8) -> usize {
        match self {
            Self::Short(character) => {
                out.push('\\');
                out.push(character);
                1
            }
            Self::Hex => {
                out.push_str("\\u00");
                for nibble in [byte >> 4, byte & 0xf] {
                    out.push(char::from_digit(u32::from(nibble), 16).unwrap_or('0'));
                }
                1
            }
            Self::LineSeparator(digit) => {
                out.push_str("\\u202");
                out.push(digit);
                3
            }
        }
    }
}

struct Writer<'out, 'indent> {
    out: &'out mut String,
    /// The text of one indentation level, or `None` for compact output.
    indent: Option<&'indent str>,
}

impl Writer<'_, '_> {
    fn value(&mut self, value: &Value<'_>, depth: usize) {
        match value {
            Value::Null => self.out.push_str("null"),
            Value::Bool(true) => self.out.push_str("true"),
            Value::Bool(false) => self.out.push_str("false"),
            Value::Number(Number::Int(int)) => write_int(self.out, *int),
            Value::Number(Number::Float(float)) => push_float(self.out, *float),
            Value::String(text) => write_str(self.out, text),
            Value::Array(elements) => self.array(elements, depth),
            Value::Object(object) => self.object(object, depth),
        }
    }

    fn array(&mut self, elements: &[Value<'_>], depth: usize) {
        self.out.push('[');
        for (index, element) in elements.iter().enumerate() {
            self.begin_item(index, depth);
            self.value(element, depth + 1);
        }
        self.end_container(elements.is_empty(), depth, ']');
    }

    fn object(&mut self, object: &Object<'_>, depth: usize) {
        self.out.push('{');
        for (index, (key, value)) in object.iter().enumerate() {
            self.begin_item(index, depth);
            write_str(self.out, key);
            self.out.push(':');
            if self.indent.is_some() {
                self.out.push(' ');
            }
            self.value(value, depth + 1);
        }
        self.end_container(object.is_empty(), depth, '}');
    }

    /// Writes what separates item `index` from what came before it.
    fn begin_item(&mut self, index: usize, depth: usize) {
        if index > 0 {
            self.out.push(',');
        }
        self.new_line(depth + 1);
    }

    fn end_container(&mut self, empty: bool, depth: usize, close: char) {
        if !empty {
            self.new_line(depth);
        }
        self.out.push(close);
    }

    /// In indented output, starts a line at `depth`.
    fn new_line(&mut self, depth: usize) {
        if let Some(indent) = self.indent {
            self.out.push('\n');
            for _ in 0..depth {
                self.out.push_str(indent);
            }
        }
    }
}

/// Appends `int` in decimal, as Go's encoder writes an integer.
pub fn write_int(out: &mut String, int: i64) {
    if int < 0 {
        out.push('-');
    }
    let mut digits = [0; 20];
    let mut used = 0;
    let mut rest = int.unsigned_abs();
    for slot in digits.iter_mut().rev() {
        *slot = u8::try_from(rest % 10).unwrap_or(0) + b'0';
        used += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    let start = digits.len() - used;
    out.extend(digits.iter().skip(start).map(|&digit| char::from(digit)));
}

/// Appends `float` as Go's encoder formats a `float64`: the shortest text
/// that reads back to the same number, in exponent form only below 1e-6 and
/// from 1e21.
fn push_float(out: &mut String, float: f64) {
    if !float.is_finite() {
        out.push_str("null");
        return;
    }
    let magnitude = float.abs();
    if magnitude != 0.0 && !(1e-6..1e21).contains(&magnitude) {
        let text = format!("{float:e}");
        match text.split_once('e') {
            Some((mantissa, exponent)) if !exponent.starts_with('-') => {
                out.push_str(mantissa);
                out.push_str("e+");
                out.push_str(exponent);
            }
            _ => out.push_str(&text),
        }
    } else {
        out.push_str(&float.to_string());
    }
}

/// Appends `raw`, the text of one valid JSON value, as Go's
/// `json.Marshal` writes a `json.RawMessage`.
///
/// White space between tokens goes, and `<`, `>`, `&`, U+2028 and
/// U+2029 are escaped. Other escapes stay as they are written.
pub fn write_compact(out: &mut String, raw: &[u8]) {
    let text = String::from_utf8_lossy(raw);
    let bytes = text.as_bytes();
    let (mut quoted, mut escaped) = (false, false);
    let (mut copied, mut at) = (0, 0);
    while let Some(&byte) = bytes.get(at) {
        let escape = match byte {
            b'<' | b'>' | b'&' => Some(Escape::Hex),
            0xe2 => Escape::of(byte, bytes.get(at + 1..)),
            _ => None,
        };
        if let Some(escape) = escape {
            out.push_str(text.get(copied..at).unwrap_or_default());
            at += escape.push(out, byte);
            copied = at;
            continue;
        }
        let space = !quoted && matches!(byte, b' ' | b'\t' | b'\n' | b'\r');
        if quoted {
            quoted = escaped || byte != b'"';
            escaped = !escaped && byte == b'\\';
        } else {
            quoted = byte == b'"';
        }
        if space {
            out.push_str(text.get(copied..at).unwrap_or_default());
            copied = at + 1;
        }
        at += 1;
    }
    out.push_str(text.get(copied..).unwrap_or_default());
}
