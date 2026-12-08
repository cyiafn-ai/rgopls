//! Writing a message, with the bytes Go's `json.Marshal` writes for it,
//! behind the `Content-Length` header.

use std::io::{self, Write};

use crate::id::Id;
use crate::message::{Message, ResponseError};

/// The bytes kept free in front of the body, where the header goes once
/// the length of the body is known: the longest header has 30.
const ROOM: usize = 32;

/// The space that fills [`ROOM`] until the header is written.
const BLANK: &str = "                                ";

/// What appends the JSON text `text` as it is. Bytes that are not UTF-8
/// become U+FFFD.
pub fn copy(text: &[u8]) -> impl FnOnce(&mut String) {
    |out| out.push_str(&gounicode::lossy(text))
}

/// One message ready to send: the header and the body in one buffer, so
/// that one write sends both.
///
/// A frame is reused: each message written into it replaces the last, and
/// the buffer keeps its size.
#[derive(Debug, Default)]
pub struct Frame {
    /// [`ROOM`] bytes that end with the header, and then the body.
    text: String,
    /// Where the header starts in `text`.
    start: usize,
    /// The header, kept to reuse its buffer.
    header: String,
}

impl Frame {
    /// A frame with no message in it.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            text: String::new(),
            start: 0,
            header: String::new(),
        }
    }

    /// Writes a call. `params` appends the parameters as JSON text; if it
    /// appends nothing they are `null`.
    pub fn call<F>(&mut self, id: &Id<'_>, method: &str, params: F)
    where
        F: FnOnce(&mut String),
    {
        self.request(Some(id), method, params);
    }

    /// Writes a notification. `params` appends the parameters as JSON
    /// text; if it appends nothing they are `null`.
    pub fn notification<F>(&mut self, method: &str, params: F)
    where
        F: FnOnce(&mut String),
    {
        self.request(None, method, params);
    }

    fn request<F>(&mut self, id: Option<&Id<'_>>, method: &str, params: F)
    where
        F: FnOnce(&mut String),
    {
        self.begin("\"method\":");
        json::write_str(&mut self.text, method);
        self.text.push_str(",\"params\":");
        self.value(params);
        self.end(id);
    }

    /// Writes the response to the call `id` that succeeded. `result`
    /// appends the result as JSON text; if it appends nothing the result
    /// is `null`.
    pub fn result<F>(&mut self, id: &Id<'_>, result: F)
    where
        F: FnOnce(&mut String),
    {
        self.begin("\"result\":");
        self.value(result);
        self.end(Some(id));
    }

    /// Writes the response to the call `id` that failed with `error`.
    pub fn error(&mut self, id: &Id<'_>, error: &ResponseError<'_>) {
        self.begin("\"error\":{\"code\":");
        json::write_int(&mut self.text, error.code);
        self.text.push_str(",\"message\":");
        json::write_str(&mut self.text, &error.message);
        if !error.data.is_empty() {
            self.text.push_str(",\"data\":");
            copy(&error.data)(&mut self.text);
        }
        self.text.push('}');
        self.end(Some(id));
    }

    /// Writes `message` again. Its parameters, result and error data are
    /// copied as they are, and a response with an error has no result, as
    /// in Go. Bytes of theirs that are not UTF-8 become U+FFFD.
    pub fn message(&mut self, message: &Message<'_>) {
        match message {
            Message::Call(call) => self.call(&call.id, &call.method, copy(call.params)),
            Message::Notification(note) => self.notification(&note.method, copy(note.params)),
            Message::Response(response) => match &response.error {
                Some(error) => self.error(&response.id, error),
                None => self.result(&response.id, copy(response.result)),
            },
        }
    }

    /// Starts a message whose first member after the version begins with
    /// `member`.
    fn begin(&mut self, member: &str) {
        self.text.clear();
        self.text.push_str(BLANK);
        self.text.push_str("{\"jsonrpc\":\"2.0\",");
        self.text.push_str(member);
    }

    /// Appends what `write` appends, or `null` if that is nothing.
    fn value<F>(&mut self, write: F)
    where
        F: FnOnce(&mut String),
    {
        let before = self.text.len();
        write(&mut self.text);
        if self.text.len() == before {
            self.text.push_str("null");
        }
    }

    /// Ends the message, with `id` as its last member if there is one, and
    /// puts the header in front of it.
    fn end(&mut self, id: Option<&Id<'_>>) {
        if let Some(id) = id {
            self.text.push_str(",\"id\":");
            id.write(&mut self.text);
        }
        self.text.push('}');
        let length = self.text.len().saturating_sub(ROOM);
        self.header.clear();
        self.header.push_str("Content-Length: ");
        json::write_int(&mut self.header, i64::try_from(length).unwrap_or(i64::MAX));
        self.header.push_str("\r\n\r\n");
        self.start = ROOM.saturating_sub(self.header.len());
        self.text.replace_range(self.start..ROOM, &self.header);
    }

    /// The message without its header: one JSON object.
    #[must_use]
    pub fn body(&self) -> &[u8] {
        self.text.as_bytes().get(ROOM..).unwrap_or_default()
    }

    /// The header and the message, as they go on the wire.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        self.text.as_bytes().get(self.start..).unwrap_or_default()
    }

    /// Sends the header and the message to `out` in one write, and
    /// flushes it.
    ///
    /// # Errors
    ///
    /// Returns the error of `out`.
    pub fn send<W: Write>(&self, out: &mut W) -> io::Result<()> {
        out.write_all(self.bytes())?;
        out.flush()
    }
}
