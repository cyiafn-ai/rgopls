//! Why a value was not decoded, in Go's words.

use std::error::Error;
use std::fmt;

use json::{Shape as Found, SyntaxError};

/// Why parameters were not decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Go returns an error with this text. gopls answers the request
    /// with a parse error that shows it.
    Error(Box<str>),
    /// gopls dereferences a nil pointer and dies. It does for an
    /// `InsertReplaceEdit` that has one of its two ranges.
    Panic,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Error(text) => text,
            Self::Panic => "runtime error: invalid memory address or nil pointer dereference",
        })
    }
}

impl Error for Failure {}

/// Why a value was not decoded, on the way out of the decoder.
#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    /// A value of a kind its place does not take: Go's
    /// `UnmarshalTypeError`. The way to the place is added on the way
    /// out, so a value that decodes pays nothing for it.
    Mismatch(Box<Mismatch>),
    /// An error with a text of its own: a decoding method of gopls's
    /// said it.
    Said(Box<str>),
    /// Go panics.
    Panic,
}

/// A value of a kind that its place does not take.
#[derive(Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// What kind of value stood there.
    found: Found,
    /// The Go type of the place.
    into: &'static str,
    /// The text of a number that the type cannot hold, or nothing.
    literal: Box<str>,
    /// The members and indices that lead to the place, the last one
    /// first, each as Go's JSON pointer spells it.
    steps: Vec<Box<str>>,
    /// Whether the place takes strings only because the type reads
    /// itself from a text, which Go adds to the message.
    text_only: bool,
}

impl Fault {
    /// A value of the kind `found` where the Go type `into` is read.
    pub(crate) fn mismatch(found: Found, into: &'static str) -> Self {
        Self::Mismatch(Box::new(Mismatch {
            found,
            into,
            literal: "".into(),
            steps: Vec::new(),
            text_only: false,
        }))
    }

    /// A number with the text `literal` where the Go type `into` cannot
    /// hold it.
    pub(crate) fn number(literal: &str, into: &'static str) -> Self {
        Self::mismatch(Found::Number, into).change(|mismatch| mismatch.literal = literal.into())
    }

    /// The same fault, of a type that reads itself from a text.
    pub(crate) fn text_only(self) -> Self {
        self.change(|mismatch| mismatch.text_only = true)
    }

    /// The same fault, seen from the object whose member `name` it is
    /// in.
    pub(crate) fn under(self, name: &str) -> Self {
        self.change(|mismatch| {
            // RFC 6901: a tilde and a slash in a name are escaped.
            let step = name.replace('~', "~0").replace('/', "~1");
            mismatch.steps.push(step.into());
        })
    }

    /// The same fault, seen from the array whose element `index` it is
    /// in.
    pub(crate) fn at(self, index: usize) -> Self {
        self.change(|mismatch| mismatch.steps.push(index.to_string().into()))
    }

    /// The same fault as a text: what Go's `json.Unmarshal` into a type
    /// with the name `root` returns. A decoding method that calls
    /// `json.Unmarshal` passes that text on.
    pub(crate) fn told(self, root: &str) -> Self {
        match self {
            Self::Mismatch(mismatch) => Self::Said(mismatch.text(root).into()),
            Self::Said(_) | Self::Panic => self,
        }
    }

    /// What the caller of the decoder is told, after a decode into a
    /// type with the name `root`.
    pub(crate) fn failure(self, root: &str) -> Failure {
        match self.told(root) {
            Self::Said(text) => Failure::Error(text),
            Self::Panic | Self::Mismatch(_) => Failure::Panic,
        }
    }

    fn change<F: FnOnce(&mut Mismatch)>(mut self, change: F) -> Self {
        if let Self::Mismatch(mismatch) = &mut self {
            change(mismatch);
        }
        self
    }
}

/// The JSON text is checked before it is decoded, so this is never
/// seen. Go would return the same error.
impl From<SyntaxError> for Fault {
    fn from(error: SyntaxError) -> Self {
        Self::Said(error.to_string().into())
    }
}

impl Mismatch {
    /// The message of Go's `UnmarshalTypeError` after a decode into a
    /// type with the name `root`.
    fn text(&self, root: &str) -> String {
        let found = match self.found {
            Found::Null => "null",
            Found::Bool => "bool",
            Found::Number => "number",
            Found::String => "string",
            Found::Array => "array",
            Found::Object => "object",
        };
        let mut text = format!("json: cannot unmarshal {found}");
        if !self.literal.is_empty() {
            text.push(' ');
            text.push_str(&self.literal);
        }
        let steps: Vec<&str> = self.steps.iter().rev().map(|step| &**step).collect();
        let way = steps.join(".");
        // Go names the type that was decoded into only when the value
        // is inside it.
        let root = if steps.is_empty() { "" } else { root };
        if way.is_empty() {
            text.push_str(" into Go value of type ");
        } else {
            // Go takes a last step of digits for an index into a slice.
            let last = way.rsplit('.').next().unwrap_or_default();
            let index = !last.is_empty() && last.bytes().all(|byte| byte.is_ascii_digit());
            text.push_str(if index {
                " into "
            } else {
                " into Go struct field "
            });
            text.push_str(root);
            text.push('.');
            text.push_str(&way);
            text.push_str(" of type ");
        }
        text.push_str(self.into);
        if self.text_only {
            text.push_str(": JSON value must be string type");
        }
        text
    }
}
