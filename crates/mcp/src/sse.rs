//! Server-sent events, read as the Go SDK's `scanEvents` reads them and
//! written as its `writeEvent` writes them.

use std::io::{self, BufRead, ErrorKind};

use gosyntax::literal::quote;

/// One event of a stream.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Event {
    /// What kind of event it is.
    pub name: String,
    /// What it carries. The data lines of the event, joined by newlines.
    pub data: Vec<u8>,
}

/// An event while its lines are read.
#[derive(Debug, Default)]
struct Draft {
    event: Event,
    /// Whether a data line has been read.
    has_data: bool,
    /// Whether the event has an id or a time to retry after, which make
    /// it an event even with no name and no data.
    has_more: bool,
}

impl Draft {
    /// Takes in the line `key: value`.
    fn field(&mut self, key: &[u8], value: &[u8]) {
        let value = value.trim_ascii();
        if key == b"event" {
            self.event.name = String::from_utf8_lossy(value).into_owned();
        } else if key == b"data" {
            if self.has_data {
                self.event.data.push(b'\n');
            }
            self.has_data = true;
            self.event.data.extend_from_slice(value);
        } else if key == b"id" || key == b"retry" {
            self.has_more |= !value.is_empty();
        }
    }

    /// The event, unless it is empty.
    fn finish(self) -> Option<Event> {
        let Self {
            event, has_more, ..
        } = self;
        let empty = event.name.is_empty() && event.data.is_empty() && !has_more;
        (!empty).then_some(event)
    }
}

/// Reads the next event of a stream, or nothing at its end.
///
/// # Errors
///
/// When the stream cannot be read, or a line has no colon.
pub fn read_event<R: BufRead>(input: &mut R) -> io::Result<Option<Event>> {
    let mut draft = Draft::default();
    loop {
        let mut line = Vec::new();
        input.read_until(b'\n', &mut line)?;
        let ended = line.last() != Some(&b'\n');
        let mut text = &*line;
        while let [rest @ .., b'\r' | b'\n'] = text {
            text = rest;
        }
        let fields: Vec<&[u8]> = text.splitn(2, |byte| *byte == b':').collect();
        if let [key, value] = *fields {
            draft.field(key, value);
        } else if !text.is_empty() {
            let shown = quote(&String::from_utf8_lossy(text));
            let message = format!("malformed line in SSE stream: {shown}");
            return Err(io::Error::new(ErrorKind::InvalidData, message));
        }
        if !text.is_empty() {
            continue;
        }
        match std::mem::take(&mut draft).finish() {
            Some(event) => return Ok(Some(event)),
            None if ended => return Ok(None),
            None => {}
        }
    }
}

/// The bytes of the event `name` that carries `data`.
#[must_use]
pub fn encode(name: &str, data: &[u8]) -> Vec<u8> {
    let mut event = format!("event: {name}\ndata: ").into_bytes();
    event.extend_from_slice(data);
    event.extend_from_slice(b"\n\n");
    event
}
