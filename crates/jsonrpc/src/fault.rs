//! The errors, worded as Go's `jsonrpc2` package words them: gopls ends
//! with that text when its input is not what it expects.

use std::error::Error;
use std::fmt;
use std::io;

use json::{Shape, SyntaxError};

use crate::message::ResponseError;

/// Why [`crate::decode()`] rejected a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The bytes are not one JSON value.
    Syntax(SyntaxError),
    /// The message, or a member of it, is a value of the wrong kind.
    Mismatch(Mismatch),
    /// The `jsonrpc` member is a string other than `"2.0"`, which is held
    /// here, or is `null`.
    Version(Box<str>),
    /// The message has no method and no id, so it is neither a request nor
    /// a response. In Go this is `ErrInvalidRequest`.
    Neither,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(error) => write!(f, "unmarshaling jsonrpc message: {error}"),
            Self::Mismatch(mismatch) => write!(f, "unmarshaling jsonrpc message: {mismatch}"),
            Self::Version(version) => {
                write!(
                    f,
                    "unmarshaling jsonrpc message: invalid RPC version {version}"
                )
            }
            Self::Neither => f.write_str("JSON RPC invalid request"),
        }
    }
}

impl Error for DecodeError {}

impl From<Mismatch> for DecodeError {
    fn from(mismatch: Mismatch) -> Self {
        Self::Mismatch(mismatch)
    }
}

/// A value of a kind that the place it stands in does not take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    found: Shape,
    place: Place,
    /// Two texts in one allocation, so that the error stays small. First
    /// the text of a number that is not a 64-bit integer where one must
    /// be, and nothing otherwise. Then the names of the members that
    /// lead to the value, as the message spells them, with a dot between
    /// them, and nothing when Go does not name the place.
    texts: Box<str>,
    /// Where the second text starts.
    split: u32,
}

/// Where a value of the wrong kind stood: the Go type it was read into,
/// as Go's `encoding/json` names it in its error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The struct whose field the value was for, or nothing for a value
    /// that was read as a whole.
    owner: &'static str,
    /// The type of the field, or of the whole value.
    kind: &'static str,
}

impl Place {
    /// The whole message, which must be an object.
    pub(crate) const MESSAGE: Self = Self::value("jsonrpc2.wireCombined");
    /// The `jsonrpc` or the `id` member, a string. Go reads these in a
    /// function of their own, so the error does not name the member.
    pub(crate) const TEXT: Self = Self::value("string");
    /// The `method` member, or the `message` member of the error: a
    /// string.
    pub(crate) const STRING: Self = Self::field("wireCombined", "string");
    /// The `error` member, an object.
    pub(crate) const ERROR: Self = Self::field("wireCombined", "jsonrpc2.WireError");
    /// The `code` member of the error, an integer.
    pub(crate) const CODE: Self = Self::field("wireCombined", "int64");
    /// The parameters of a `$/cancelRequest`, which must be an object.
    pub(crate) const CANCEL: Self = Self::value("protocol.CancelParams");

    /// A value that is read as a whole into the Go type `kind`.
    #[must_use]
    pub const fn value(kind: &'static str) -> Self {
        Self { owner: "", kind }
    }

    /// A field of the Go struct `owner`, of the type `kind`.
    #[must_use]
    pub const fn field(owner: &'static str, kind: &'static str) -> Self {
        Self { owner, kind }
    }
}

impl Mismatch {
    /// The mismatch of a value of the shape `found` at `place`, which the
    /// members `path` lead to: their names as the text spells them, with
    /// a dot between them, and nothing for a whole value.
    #[must_use]
    pub fn new(found: Shape, place: Place, path: &str) -> Self {
        Self {
            found,
            place,
            texts: path.into(),
            split: 0,
        }
    }

    /// The number's text and the path.
    fn texts(&self) -> (&str, &str) {
        let split = usize::try_from(self.split).unwrap_or(usize::MAX);
        self.texts.split_at_checked(split).unwrap_or(("", ""))
    }

    /// The same mismatch with the number's text `literal` and the path
    /// `path`. A text beyond 4 GiB is dropped, and no message is that
    /// long.
    fn with(self, literal: &str, path: &str) -> Self {
        let (texts, split) = u32::try_from(literal.len()).map_or_else(
            |_| (path.into(), 0),
            |split| ([literal, path].concat().into(), split),
        );
        Self {
            texts,
            split,
            ..self
        }
    }

    /// The same mismatch at the place the members `path` lead to.
    pub(crate) fn at(self, path: &str) -> Self {
        let literal = self.texts().0.to_owned();
        self.with(&literal, path)
    }

    /// The same mismatch, of the number with the text `literal`, which Go
    /// shows when a number is not the integer it must be.
    pub(crate) fn of_number(self, literal: &str) -> Self {
        let path = self.texts().1.to_owned();
        self.with(literal, &path)
    }
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let found = match self.found {
            Shape::Null => "null",
            Shape::Bool => "bool",
            Shape::Number => "number",
            Shape::String => "string",
            Shape::Array => "array",
            Shape::Object => "object",
        };
        f.write_str("json: cannot unmarshal ")?;
        f.write_str(found)?;
        let (literal, path) = self.texts();
        if !literal.is_empty() {
            write!(f, " {literal}")?;
        }
        let Place { owner, kind } = self.place;
        if owner.is_empty() {
            return write!(f, " into Go value of type {kind}");
        }
        write!(f, " into Go struct field {owner}.{path} of type {kind}")
    }
}

/// Why [`crate::Reader::read`] returned no message.
#[derive(Debug)]
pub enum ReadError {
    /// The input ended where a header line should start, or inside one.
    /// This is how a stream ends when the other side closes it between
    /// messages.
    Closed,
    /// Reading a header line failed.
    Header(io::Error),
    /// A header line has no colon. This holds the line, quoted as Go
    /// quotes a string.
    Line(Box<str>),
    /// The value of `Content-Length`, held here, is not a 32-bit integer.
    Length(Box<[u8]>),
    /// `Content-Length` is this number, which is not above zero.
    NotPositive(i32),
    /// The headers ended and none was `Content-Length`.
    NoLength,
    /// The input ended right after the headers.
    NoBody,
    /// The input ended inside the body.
    ShortBody,
    /// Reading the body failed.
    Body(io::Error),
}

/// Writes the text of Go's error. A `Content-Length` value that is not
/// UTF-8 shows U+FFFD where Go has the bytes themselves.
impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("failed reading header line: EOF"),
            Self::Header(error) => write!(f, "failed reading header line: {error}"),
            Self::Line(line) => write!(f, "invalid header line {line}"),
            Self::Length(value) => {
                let value = String::from_utf8_lossy(value);
                write!(f, "failed parsing Content-Length: {value}")
            }
            Self::NotPositive(length) => write!(f, "invalid Content-Length: {length}"),
            Self::NoLength => f.write_str("missing Content-Length header"),
            Self::NoBody => f.write_str("EOF"),
            Self::ShortBody => f.write_str("unexpected EOF"),
            Self::Body(error) => error.fmt(f),
        }
    }
}

impl Error for ReadError {}

/// Why [`crate::Conn::receive`] dealt with no message, which ends a
/// connection as it ends Go's.
#[derive(Debug)]
pub enum Stop {
    /// No message could be read. [`ReadError::Closed`] is the other side
    /// closing the stream between messages.
    Read(ReadError),
    /// What was read is no message.
    Decode(DecodeError),
}

/// Writes the text of the error Go's connection ends with.
impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => error.fmt(f),
            Self::Decode(error) => error.fmt(f),
        }
    }
}

impl Error for Stop {}

/// Why a call has no result.
#[derive(Debug)]
pub enum CallError {
    /// The other side answered with this error.
    Refused(Box<ResponseError<'static>>),
    /// The connection ended before the answer came.
    Closed,
    /// The call could not be sent.
    Send(io::Error),
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(error) => f.write_str(&error.message),
            Self::Closed => f.write_str("the connection ended before the answer"),
            Self::Send(error) => error.fmt(f),
        }
    }
}

impl Error for CallError {}

#[cfg(test)]
mod tests {
    use json::Shape;

    use super::{Mismatch, Place};

    /// A mismatch holds the number's text and the path in one text, and
    /// neither of the two ways to set one of them loses the other.
    #[test]
    fn a_mismatch_keeps_the_number_and_the_path_apart() {
        let wrong = Mismatch::new(Shape::Number, Place::CODE, "a.b");
        let cases = [
            (wrong.clone(), " ", "a.b"),
            (wrong.clone().of_number("1.5"), " 1.5 ", "a.b"),
            (wrong.clone().of_number("1.5").at("c"), " 1.5 ", "c"),
            (wrong.clone().at("").of_number("2e9"), " 2e9 ", ""),
            (wrong.of_number("1.5").of_number(""), " ", "a.b"),
        ];
        for (wrong, number, path) in cases {
            let want = format!(
                "json: cannot unmarshal number{number}into Go struct field wireCombined.{path} of type int64"
            );
            assert_eq!(wrong.to_string(), want);
        }
    }
}
