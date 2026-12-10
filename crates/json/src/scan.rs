//! The scanner: it checks a JSON text as the parser does and builds
//! nothing. It reports the members of a top-level object as the bytes they
//! were written with, for readers that decode some members and pass the
//! rest on, as Go does with `json.RawMessage`.

use std::borrow::Cow;

use crate::cursor::Cursor;
use crate::fault::{Context, SyntaxError};
use crate::parse::MAX_DEPTH;

/// What kind of value a JSON text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool,
    /// A number.
    Number,
    /// A string.
    String,
    /// An array.
    Array,
    /// An object.
    Object,
}

impl Shape {
    /// The shape of the value whose text starts with `byte`, if a value
    /// can start with it. White space is not part of a value.
    #[must_use]
    pub const fn starting(byte: u8) -> Option<Self> {
        Some(match byte {
            b'n' => Self::Null,
            b't' | b'f' => Self::Bool,
            b'-' | b'0'..=b'9' => Self::Number,
            b'"' => Self::String,
            b'[' => Self::Array,
            b'{' => Self::Object,
            _ => return None,
        })
    }
}

/// Checks that `input` is one JSON value, as [`crate::parse()`] does, and
/// returns its shape.
///
/// If the value is an object, `visit` gets each of its members in the
/// order written: the key, and the text of the value with no white space
/// around it.
///
/// Nothing is allocated unless a key holds an escape. `visit` runs before
/// the rest of the input is checked, so what it collected means nothing
/// when this returns an error.
///
/// # Errors
///
/// Returns the syntax error [`crate::parse()`] returns for `input`.
pub fn members<'a, F>(input: &'a [u8], mut visit: F) -> Result<Shape, SyntaxError>
where
    F: FnMut(Cow<'a, str>, &'a [u8]),
{
    let mut cursor = Cursor::new(input);
    let Some(byte) = cursor.peek_after_space() else {
        return Err(cursor.unexpected_end());
    };
    let Some(shape) = Shape::starting(byte) else {
        return Err(cursor.invalid(Context::BeginValue));
    };
    if shape != Shape::Object {
        skip(&mut cursor, 0)?;
    } else if !cursor.open(0, b'}')? {
        loop {
            let key = cursor.key()?;
            visit(key, raw(&mut cursor, 1)?);
            if cursor.separator(b'}', Context::AfterPair)? {
                break;
            }
        }
    }
    cursor.end()?;
    Ok(shape)
}

/// Reads the value at `cursor`, which stands inside `depth` open
/// containers, and returns its text with no white space around it. The
/// value is checked as [`crate::parse()`] checks it, and nothing is
/// built.
///
/// # Errors
///
/// Returns the syntax error of the value.
pub fn raw<'a>(cursor: &mut Cursor<'a>, depth: usize) -> Result<&'a [u8], SyntaxError> {
    cursor.peek_after_space();
    let start = cursor.pos;
    skip(cursor, depth)?;
    Ok(cursor.input.get(start..cursor.pos).unwrap_or_default())
}

/// Whether Go's `encoding/json` reads the member `written` into the
/// field with the name `field`, which is ASCII.
///
/// It does when the names are the same, or are by Go's
/// `strings.EqualFold`, for which case does not count. Two characters
/// outside ASCII fold to a letter: U+017F, the long s, and U+212A, the
/// kelvin sign.
#[must_use]
pub fn is_field(written: &str, field: &str) -> bool {
    // A character outside ASCII takes two bytes at least and folds to
    // one letter at most. So names of one length are the same only if
    // their bytes are, up to case, and that is almost every call.
    if written.len() <= field.len() {
        return written.eq_ignore_ascii_case(field);
    }
    let folded = |ch: char| match ch {
        '\u{17f}' => 's',
        '\u{212a}' => 'k',
        other => other.to_ascii_lowercase(),
    };
    written
        .chars()
        .map(folded)
        .eq(field.chars().map(|ch| ch.to_ascii_lowercase()))
}

/// The words of 64 bits that hold one bit for each level of nesting.
const WORDS: usize = MAX_DEPTH.div_ceil(64);

/// The containers that are open, innermost last: a set bit is an object.
struct Nest {
    objects: [u64; WORDS],
    /// How many containers are open, the ones around the scanned value
    /// included.
    depth: usize,
    /// How many of them are around the scanned value.
    outer: usize,
}

impl Nest {
    /// Opens a container.
    fn push(&mut self, object: bool) {
        if let Some(word) = self.objects.get_mut(self.depth / 64) {
            let bit = 1 << (self.depth % 64);
            *word = if object { *word | bit } else { *word & !bit };
        }
        self.depth += 1;
    }

    /// Whether the innermost open container of the scanned value is an
    /// object, or `None` when the value has no open container.
    fn innermost(&self) -> Option<bool> {
        let level = self
            .depth
            .checked_sub(1)
            .filter(|&level| level >= self.outer)?;
        let word = self.objects.get(level / 64)?;
        Some(word >> (level % 64) & 1 == 1)
    }
}

/// Reads one value, which sits inside `outer` open containers.
fn skip(cursor: &mut Cursor<'_>, outer: usize) -> Result<(), SyntaxError> {
    let objects = [0; WORDS];
    let depth = outer;
    let mut nest = Nest {
        objects,
        depth,
        outer,
    };
    loop {
        if begin(cursor, &mut nest)? && close(cursor, &mut nest)? {
            return Ok(());
        }
    }
}

/// Reads a scalar or an empty container and returns `true`, or opens a
/// container and returns `false`: its first value comes next.
fn begin(cursor: &mut Cursor<'_>, nest: &mut Nest) -> Result<bool, SyntaxError> {
    let Some(byte) = cursor.peek_after_space() else {
        return Err(cursor.unexpected_end());
    };
    let object = byte == b'{';
    match byte {
        b'{' | b'[' => {
            if cursor.open(nest.depth, if object { b'}' } else { b']' })? {
                return Ok(true);
            }
            if object {
                cursor.skip_key()?;
            }
            nest.push(object);
            Ok(false)
        }
        b'"' => cursor.skip_string().map(|()| true),
        b'-' | b'0'..=b'9' => cursor.number().map(|_| true),
        b't' => cursor.literal("true").map(|()| true),
        b'f' => cursor.literal("false").map(|()| true),
        b'n' => cursor.literal("null").map(|()| true),
        _ => Err(cursor.invalid(Context::BeginValue)),
    }
}

/// Reads what follows a finished value: the closing bracket of every
/// container that ends there. Returns `true` once the scanned value is
/// whole, and `false` after a comma, when another value comes next.
fn close(cursor: &mut Cursor<'_>, nest: &mut Nest) -> Result<bool, SyntaxError> {
    while let Some(object) = nest.innermost() {
        let (bracket, context) = if object {
            (b'}', Context::AfterPair)
        } else {
            (b']', Context::AfterElement)
        };
        if !cursor.separator(bracket, context)? {
            if object {
                cursor.skip_key()?;
            }
            return Ok(false);
        }
        nest.depth -= 1;
    }
    Ok(true)
}

/// Whether [`members`] and [`crate::parse()`] make the same of `input`:
/// the same error, or the same shape and, member by member, the same key
/// and a text that parses to the same value and has no space around it.
#[cfg(test)]
pub fn agrees_with_parse(input: &[u8]) -> bool {
    use crate::Value;

    let parsed = crate::parse(input);
    let no_members = crate::Object::new();
    let mut expected = match &parsed {
        Ok(Value::Object(object)) => object.iter(),
        _ => no_members.iter(),
    };
    let mut same = true;
    let scanned = members(input, |key, text| {
        let ends = [text.first(), text.last()].map(|end| end.is_some_and(u8::is_ascii_whitespace));
        let value = crate::parse(text).ok();
        same &= ends == [false; 2] && expected.next() == value.as_ref().map(|value| (&*key, value));
    });
    same &= expected.next().is_none();
    match (&parsed, scanned) {
        (Err(parse_error), Err(scan_error)) => *parse_error == scan_error,
        (Ok(value), Ok(shape)) => same && tests::shape_of(value) == shape,
        _ => false,
    }
}

/// How deep arrays and objects nest in the JSON text `input`: 0 for a
/// text with neither, 1 for `[1]`, 2 for `[{}]`. Go's encoder refuses a
/// value deeper than 10,000.
///
/// The text is taken to be valid: brackets inside strings do not count,
/// and nothing else is checked.
#[must_use]
pub fn depth(input: &[u8]) -> usize {
    let (mut deepest, mut open, mut quoted, mut escaped) = (0, 0_usize, false, false);
    for &byte in input {
        if quoted {
            match byte {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'[' | b'{' => {
                open += 1;
                deepest = deepest.max(open);
            }
            b']' | b'}' => open = open.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

#[cfg(test)]
mod tests {
    use super::{Shape, agrees_with_parse, members};
    use crate::{MAX_DEPTH, Value};

    pub fn shape_of(value: &Value<'_>) -> Shape {
        match value {
            Value::Null => Shape::Null,
            Value::Bool(_) => Shape::Bool,
            Value::Number(_) => Shape::Number,
            Value::String(_) => Shape::String,
            Value::Array(_) => Shape::Array,
            Value::Object(_) => Shape::Object,
        }
    }

    /// Texts with every kind of value, nesting, spacing and mistake.
    const TEXTS: [&str; 46] = [
        "null",
        " true ",
        "false",
        "-0",
        "12.5e-3",
        "\"a\\nb\\u00e9\\ud83d\\ude00\"",
        "[]",
        "[ ]",
        "[1,[2,[3,{\"a\":[]}]],\"x\"]",
        "{}",
        "{ }",
        "{\"a\":1}",
        " {\"a\" : 1 , \"b\":[1, 2 ,{\"c\":null}], \"a\":\t\"x y\"\n,\"\\u0061\\\"\":{ }} ",
        "{\"a\":{\"b\":{\"c\":[[[{}]]]}},\"d\":[{},[],\"\",0,true,false,null]}",
        "[{\"a\":1},[2],{\"b\":[3]},[[4]],{\"c\":{\"d\":5}}]",
        "{\"k\":[{\"a\":1},[2],{\"b\":[3]},[[4]]],\"l\":[[1],{\"m\":2}]}",
        "",
        " ",
        "x",
        "nul",
        "nulL",
        "tru",
        "fals",
        "-",
        "1.",
        "1e",
        "01",
        "\"abc",
        "\"a\\x\"",
        "\"a\\u12\"",
        "\"a\nb\"",
        "[",
        "[1",
        "[1,",
        "[1 2]",
        "[1,]",
        "{",
        "{\"a\"",
        "{\"a\":",
        "{\"a\":1",
        "{\"a\":1,",
        "{\"a\":1,}",
        "{\"a\" 1}",
        "{a:1}",
        "{\"a\":[1,{\"b\":tru}]}",
        "{\"a\":1} x",
    ];

    #[test]
    fn the_scanner_agrees_with_the_parser() {
        for text in TEXTS {
            assert!(agrees_with_parse(text.as_bytes()), "{text}");
        }
    }

    #[test]
    fn members_are_reported_as_written() {
        let text = b" {\"a\" : [1, 2] , \"b\\n\":\"x\",\"a\":{ \"c\" : null }\n} ";
        let mut found = Vec::new();
        let shape = members(text, |key, value| {
            found.push(format!("{key:?}={}", String::from_utf8_lossy(value)));
        });
        assert_eq!(shape, Ok(Shape::Object));
        let expected = ["\"a\"=[1, 2]", "\"b\\n\"=\"x\"", "\"a\"={ \"c\" : null }"];
        assert_eq!(found, expected);
    }

    #[test]
    fn a_value_that_is_no_object_has_a_shape_and_no_members() {
        let shapes = [
            ("null", Shape::Null),
            ("true", Shape::Bool),
            ("false", Shape::Bool),
            ("-1", Shape::Number),
            ("7", Shape::Number),
            ("\"\"", Shape::String),
            ("[{\"a\":1}]", Shape::Array),
            ("{}", Shape::Object),
        ];
        for (text, shape) in shapes {
            let mut visits = 0;
            assert_eq!(members(text.as_bytes(), |_, _| visits += 1), Ok(shape));
            assert_eq!(visits, 0, "{text}");
        }
        assert_eq!(Shape::starting(b' '), None);
        assert_eq!(Shape::starting(b'}'), None);
    }

    #[test]
    fn nesting_is_limited_as_in_the_parser() {
        for depth in [MAX_DEPTH - 1, MAX_DEPTH, MAX_DEPTH + 1] {
            let arrays = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
            assert!(agrees_with_parse(arrays.as_bytes()), "{depth} arrays");
            let objects = format!("{}1{}", "{\"a\":".repeat(depth), "}".repeat(depth));
            assert!(agrees_with_parse(objects.as_bytes()), "{depth} objects");
            let mixed = format!("{}{}", "[{\"a\":".repeat(depth / 2), "}]".repeat(depth / 2));
            assert!(agrees_with_parse(mixed.as_bytes()), "{depth} mixed");
            let member = format!("{{\"a\":{arrays}}}");
            assert!(agrees_with_parse(member.as_bytes()), "{depth} in a member");
        }
    }
}
