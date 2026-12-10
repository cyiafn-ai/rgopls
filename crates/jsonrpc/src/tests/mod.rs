//! The tests of Go's `wire_test.go`, and the comparison with the Go
//! package itself on recorded answers.

mod bursts;
mod depths;
mod ends;
mod frames;
mod messages;
mod queues;
mod talks;
mod wire;
mod workers;

use gosyntax::literal::{quote, quote_bytes};

use super::{Frame, Message, ResponseError};

/// The parts of `message` in the form that `tools/gofixtures` writes for
/// Go: the kind, then the id, the method and the parameters, or the id,
/// the result and the error.
fn parts(message: &Message<'_>) -> String {
    match message {
        Message::Call(call) => {
            let (id, method) = (call.id.quoted(), quote(&call.method));
            format!("call {id} {method} {}", quote_bytes(call.params))
        }
        Message::Notification(note) => {
            format!(
                "notify {} {}",
                quote(&note.method),
                quote_bytes(note.params)
            )
        }
        Message::Response(response) => {
            let (id, result) = (response.id.quoted(), quote_bytes(response.result));
            let error = response
                .error
                .as_ref()
                .map_or_else(|| "nil".into(), failure);
            format!("response {id} {result} {error}")
        }
    }
}

/// The message `body` behind its header, as it arrives.
fn framed(body: &[u8]) -> Vec<u8> {
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    [header.as_bytes(), body].concat()
}

/// The parts of an error.
fn failure(error: &ResponseError<'_>) -> String {
    let data = if error.data.is_empty() {
        "nil".into()
    } else {
        quote_bytes(&error.data)
    };
    format!("{} {} {data}", error.code, quote(&error.message))
}

/// The bytes a [`Frame`] writes for `message`, quoted, or `-` if the
/// message holds JSON text that Go would not copy as it is.
fn marshalled(message: &Message<'_>) -> String {
    let written = match message {
        Message::Call(call) => call.params,
        Message::Notification(note) => note.params,
        Message::Response(response) => {
            let error = response.error.as_ref();
            error.map_or(response.result, |error| &error.data)
        }
    };
    if !go_copies(written) {
        return "-".into();
    }
    let mut frame = Frame::new();
    frame.message(message);
    quote_bytes(frame.body())
}

/// Whether Go's `json.Marshal` writes the JSON text `text` as it is. It
/// drops white space between tokens, escapes the characters that HTML and
/// JavaScript give a meaning, and the recorder also sets aside a text that
/// is not UTF-8.
fn go_copies(text: &[u8]) -> bool {
    let Ok(text) = str::from_utf8(text) else {
        return false;
    };
    let (mut in_string, mut escaped) = (false, false);
    for ch in text.chars() {
        let space = matches!(ch, ' ' | '\t' | '\r' | '\n') && !in_string;
        if space || matches!(ch, '<' | '>' | '&' | '\u{2028}' | '\u{2029}') {
            return false;
        }
        in_string ^= ch == '"' && !escaped;
        escaped = ch == '\\' && !escaped;
    }
    true
}
