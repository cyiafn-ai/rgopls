//! Values that stand one after the other in a text, read as Go's
//! `json.Decoder` reads them: what the `go` command prints.

use json::{Cursor, Kind, SyntaxError};

use crate::decode::decode;
use crate::fault::Failure;
use crate::schema::TypeId;
use crate::tree::Tree;

/// The values of a text, each decoded into one type, as the loop
/// `for dec.More() { dec.Decode(&value) }` of Go gives them.
///
/// The loop ends where the text does, and also before a closing
/// bracket or brace, which is where `More` says no. A value that does
/// not decode is the last item: Go's error for it.
#[derive(Clone, Debug)]
pub struct Stream<'a> {
    /// The type every value is decoded into.
    kind: TypeId,
    /// The text.
    text: &'a [u8],
    /// How much of it is read.
    pos: usize,
}

impl<'a> Stream<'a> {
    /// The values of `text`, each to be decoded into `kind`.
    #[must_use]
    pub const fn new(kind: TypeId, text: &'a [u8]) -> Self {
        Self { kind, text, pos: 0 }
    }

    /// How many bytes of the text are read.
    #[must_use]
    pub const fn pos(&self) -> usize {
        self.pos
    }

    /// Whether another value follows: Go's `More`, which says no at
    /// the end of the text and before a closing bracket or brace.
    #[must_use]
    pub fn more(&self) -> bool {
        let mut cursor = Cursor {
            input: self.text,
            pos: self.pos,
        };
        cursor
            .peek_after_space()
            .is_some_and(|byte| !matches!(byte, b']' | b'}'))
    }

    /// The next value: Go's `Decode`, which does not ask `more`
    /// first. After an error nothing follows.
    ///
    /// # Errors
    ///
    /// Go's error for a value that does not decode, and `EOF` when the
    /// text is at its end.
    pub fn value(&mut self) -> Result<Tree<'a>, Failure> {
        let mut cursor = Cursor {
            input: self.text,
            pos: self.pos,
        };
        if cursor.peek_after_space().is_none() {
            return Err(Failure::Error("EOF".into()));
        }
        // The text of the value is checked first: what is wrong with
        // its syntax counts before what does not fit the type.
        let value = json::raw(&mut cursor, 0);
        self.pos = cursor.pos;
        let decoded = match value {
            Ok(value) => decode(self.kind, value),
            Err(error) => Err(worded(error)),
        };
        if decoded.is_err() {
            self.pos = self.text.len();
        }
        decoded
    }
}

/// The text of `error` as a `json.Decoder` words it: an input that
/// ends inside a value is the end of a file to it.
fn worded(error: SyntaxError) -> Failure {
    let text = match error.kind {
        Kind::UnexpectedEnd => "unexpected EOF".to_owned(),
        Kind::InvalidCharacter { .. } | Kind::InvalidEscape(_) | Kind::MaxDepth => {
            error.to_string()
        }
    };
    Failure::Error(text.into())
}

impl<'a> Iterator for Stream<'a> {
    type Item = Result<Tree<'a>, Failure>;

    fn next(&mut self) -> Option<Self::Item> {
        self.more().then(|| self.value())
    }
}
