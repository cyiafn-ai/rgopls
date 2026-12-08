//! The parser. It keeps its own stack of open containers instead of
//! recursing, so nesting depth costs heap, never thread stack.

use std::borrow::Cow;

use crate::cursor::Cursor;
use crate::fault::{Context, SyntaxError};
use crate::value::{Number, Object, Value};

/// The deepest nesting of arrays and objects that [`parse()`] accepts.
///
/// Go's limit is 10,000. This one is lower so that dropping, comparing and
/// writing a parsed value, which recurse, stay well inside a thread's stack.
/// Real LSP messages nest a few dozen levels.
pub const MAX_DEPTH: usize = 1000;

/// Parses one JSON value that spans all of `input`.
///
/// Strings with no escapes borrow from `input`. Invalid UTF-8 inside a string
/// becomes U+FFFD, as in Go.
///
/// # Errors
///
/// Returns the first syntax error, worded as Go's `encoding/json` words it.
pub fn parse(input: &[u8]) -> Result<Value<'_>, SyntaxError> {
    let mut parser = Parser {
        cursor: Cursor::new(input),
        open: Vec::new(),
    };
    loop {
        let Some(value) = parser.begin_value()? else {
            continue;
        };
        if let Some(root) = parser.complete(value)? {
            parser.cursor.end()?;
            return Ok(root);
        }
    }
}

/// A container whose closing bracket has not been read yet.
enum Open<'a> {
    Array(Vec<Value<'a>>),
    Object {
        members: Object<'a>,
        /// The key whose value is being read.
        key: Cow<'a, str>,
    },
}

struct Parser<'a> {
    cursor: Cursor<'a>,
    open: Vec<Open<'a>>,
}

impl<'a> Parser<'a> {
    /// Reads a scalar or an empty container and returns it, or opens a
    /// container and returns `None`: its first value comes next.
    fn begin_value(&mut self) -> Result<Option<Value<'a>>, SyntaxError> {
        let Some(byte) = self.cursor.peek_after_space() else {
            return Err(self.cursor.unexpected_end());
        };
        let value = match byte {
            b'{' => return self.open_object(),
            b'[' => return self.open_array(),
            b'"' => Value::String(self.cursor.string()?),
            b'-' | b'0'..=b'9' => Value::Number(number(self.cursor.number()?)),
            b't' => self.cursor.literal("true").map(|()| Value::Bool(true))?,
            b'f' => self.cursor.literal("false").map(|()| Value::Bool(false))?,
            b'n' => self.cursor.literal("null").map(|()| Value::Null)?,
            _ => return Err(self.cursor.invalid(Context::BeginValue)),
        };
        Ok(Some(value))
    }

    fn open_array(&mut self) -> Result<Option<Value<'a>>, SyntaxError> {
        if self.cursor.open(self.open.len(), b']')? {
            return Ok(Some(Value::Array(Vec::new())));
        }
        self.open.push(Open::Array(Vec::new()));
        Ok(None)
    }

    fn open_object(&mut self) -> Result<Option<Value<'a>>, SyntaxError> {
        if self.cursor.open(self.open.len(), b'}')? {
            return Ok(Some(Value::Object(Object::new())));
        }
        let key = self.cursor.key()?;
        let members = Object::new();
        self.open.push(Open::Object { members, key });
        Ok(None)
    }

    /// Gives a finished `value` to the innermost open container and closes
    /// every container that ends right after it. Returns the root value once
    /// nothing is open.
    fn complete(&mut self, mut value: Value<'a>) -> Result<Option<Value<'a>>, SyntaxError> {
        loop {
            let Some(open) = self.open.pop() else {
                return Ok(Some(value));
            };
            match self.attach(open, value)? {
                Some(closed) => value = closed,
                None => return Ok(None),
            }
        }
    }

    /// Adds `value` to `open`. Returns the container as a value if its closing
    /// bracket follows, else puts it back and returns `None`.
    fn attach(
        &mut self,
        open: Open<'a>,
        value: Value<'a>,
    ) -> Result<Option<Value<'a>>, SyntaxError> {
        match open {
            Open::Array(mut elements) => {
                elements.push(value);
                if self.cursor.separator(b']', Context::AfterElement)? {
                    return Ok(Some(Value::Array(elements)));
                }
                self.open.push(Open::Array(elements));
            }
            Open::Object { mut members, key } => {
                members.push(key, value);
                if self.cursor.separator(b'}', Context::AfterPair)? {
                    return Ok(Some(Value::Object(members)));
                }
                let key = self.cursor.key()?;
                self.open.push(Open::Object { members, key });
            }
        }
        Ok(None)
    }
}

/// The value of a number literal.
fn number(text: &str) -> Number {
    // Go keeps the sign of `-0`, which only a float can hold. A literal
    // with a fraction or an exponent is no integer to `parse` either.
    if text != "-0"
        && let Ok(int) = text.parse()
    {
        return Number::Int(int);
    }
    Number::Float(text.parse().unwrap_or(f64::NAN))
}
