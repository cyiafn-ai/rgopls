//! The parser. It keeps its own stack of open containers instead of
//! recursing, so nesting depth costs heap, never thread stack.

use std::borrow::Cow;

use crate::fault::{Context, Kind, Rune, SyntaxError};
use crate::string;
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
        input,
        pos: 0,
        open: Vec::new(),
    };
    loop {
        let Some(value) = parser.begin_value()? else {
            continue;
        };
        if let Some(root) = parser.complete(value)? {
            let trailing = parser.peek_after_space();
            return trailing.map_or(Ok(root), |_| Err(parser.invalid(Context::AfterTopLevel)));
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
    input: &'a [u8],
    pos: usize,
    open: Vec<Open<'a>>,
}

impl<'a> Parser<'a> {
    /// Reads a scalar or an empty container and returns it, or opens a
    /// container and returns `None`: its first value comes next.
    fn begin_value(&mut self) -> Result<Option<Value<'a>>, SyntaxError> {
        let Some(byte) = self.peek_after_space() else {
            return Err(self.unexpected_end());
        };
        match byte {
            b'{' => self.open_object(),
            b'[' => self.open_array(),
            b'"' => Ok(Some(Value::String(self.string()?))),
            b'-' | b'0'..=b'9' => Ok(Some(Value::Number(self.number()?))),
            b't' => self.literal("true", Value::Bool(true)),
            b'f' => self.literal("false", Value::Bool(false)),
            b'n' => self.literal("null", Value::Null),
            _ => Err(self.invalid(Context::BeginValue)),
        }
    }

    fn open_array(&mut self) -> Result<Option<Value<'a>>, SyntaxError> {
        self.enter()?;
        if self.peek_after_space() == Some(b']') {
            self.pos += 1;
            return Ok(Some(Value::Array(Vec::new())));
        }
        self.open.push(Open::Array(Vec::new()));
        Ok(None)
    }

    fn open_object(&mut self) -> Result<Option<Value<'a>>, SyntaxError> {
        self.enter()?;
        if self.peek_after_space() == Some(b'}') {
            self.pos += 1;
            return Ok(Some(Value::Object(Object::new())));
        }
        let key = self.key()?;
        let members = Object::new();
        self.open.push(Open::Object { members, key });
        Ok(None)
    }

    /// Reads the opening bracket of a container, if it is not nested too deep.
    const fn enter(&mut self) -> Result<(), SyntaxError> {
        self.pos += 1;
        if self.open.len() >= MAX_DEPTH {
            let offset = self.pos;
            let kind = Kind::MaxDepth;
            return Err(SyntaxError { offset, kind });
        }
        Ok(())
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
                if self.separator(b']', Context::AfterElement)? {
                    return Ok(Some(Value::Array(elements)));
                }
                self.open.push(Open::Array(elements));
            }
            Open::Object { mut members, key } => {
                members.push(key, value);
                if self.separator(b'}', Context::AfterPair)? {
                    return Ok(Some(Value::Object(members)));
                }
                let key = self.key()?;
                self.open.push(Open::Object { members, key });
            }
        }
        Ok(None)
    }

    /// Reads the byte after a container's value: `true` for `close`, `false`
    /// for a comma.
    fn separator(&mut self, close: u8, context: Context) -> Result<bool, SyntaxError> {
        let Some(byte) = self.peek_after_space() else {
            return Err(self.unexpected_end());
        };
        if byte != close && byte != b',' {
            return Err(self.invalid(context));
        }
        self.pos += 1;
        Ok(byte == close)
    }

    /// Reads an object key and the colon after it.
    fn key(&mut self) -> Result<Cow<'a, str>, SyntaxError> {
        match self.peek_after_space() {
            Some(b'"') => {}
            Some(_) => return Err(self.invalid(Context::BeginKey)),
            None => return Err(self.unexpected_end()),
        }
        let key = self.string()?;
        match self.peek_after_space() {
            Some(b':') => self.pos += 1,
            Some(_) => return Err(self.invalid(Context::AfterKey)),
            None => return Err(self.unexpected_end()),
        }
        Ok(key)
    }

    fn string(&mut self) -> Result<Cow<'a, str>, SyntaxError> {
        let rest = self.input.get(self.pos + 1..).unwrap_or_default();
        match string::decode(rest) {
            Ok(decoded) => {
                self.pos += 1 + decoded.consumed;
                Ok(decoded.text)
            }
            Err(error) => Err(SyntaxError {
                offset: self.pos + 1 + error.offset,
                kind: error.kind,
            }),
        }
    }

    fn literal(
        &mut self,
        word: &'static str,
        value: Value<'a>,
    ) -> Result<Option<Value<'a>>, SyntaxError> {
        for expecting in word.bytes() {
            match self.input.get(self.pos) {
                Some(&byte) if byte == expecting => self.pos += 1,
                Some(_) => return Err(self.invalid(Context::Literal { word, expecting })),
                None => return Err(self.unexpected_end()),
            }
        }
        Ok(Some(value))
    }

    fn number(&mut self) -> Result<Number, SyntaxError> {
        let start = self.pos;
        if self.input.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        if self.input.get(self.pos) == Some(&b'0') {
            self.pos += 1;
        } else {
            self.digits(start)?;
        }
        let fraction = self.input.get(self.pos) == Some(&b'.');
        if fraction {
            self.pos += 1;
            self.digits(start)?;
        }
        let exponent = matches!(self.input.get(self.pos), Some(b'e' | b'E'));
        if exponent {
            self.pos += 1;
            if matches!(self.input.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            self.digits(start)?;
        }
        let integer = !fraction && !exponent;
        let text = self.input.get(start..self.pos).unwrap_or_default();
        // The bytes are ASCII digits, signs, a point and an exponent mark.
        let text = str::from_utf8(text).unwrap_or_default();
        // Go keeps the sign of `-0`, which only a float can hold.
        if integer
            && text != "-0"
            && let Ok(int) = text.parse()
        {
            return Ok(Number::Int(int));
        }
        Ok(Number::Float(text.parse().unwrap_or(f64::NAN)))
    }

    /// Reads one or more digits of the number that began at `start`.
    fn digits(&mut self, start: usize) -> Result<(), SyntaxError> {
        match self.input.get(self.pos) {
            Some(b'0'..=b'9') => {}
            Some(_) => return Err(self.invalid(Context::Number)),
            None => {
                let kind = Kind::UnexpectedEnd;
                return Err(SyntaxError {
                    offset: start,
                    kind,
                });
            }
        }
        while matches!(self.input.get(self.pos), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        Ok(())
    }

    /// Skips white space and returns the byte it stops at, without reading it.
    fn peek_after_space(&mut self) -> Option<u8> {
        let rest = self.input.get(self.pos..)?;
        let space = rest
            .iter()
            .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
            .count();
        self.pos += space;
        rest.get(space).copied()
    }

    /// The error for the unread character at the current position.
    fn invalid(&self, context: Context) -> SyntaxError {
        let rest = self.input.get(self.pos..).unwrap_or_default();
        let what = Rune::first(rest);
        SyntaxError {
            offset: self.pos + what.len(),
            kind: Kind::InvalidCharacter { what, context },
        }
    }

    const fn unexpected_end(&self) -> SyntaxError {
        SyntaxError {
            offset: self.input.len(),
            kind: Kind::UnexpectedEnd,
        }
    }
}
