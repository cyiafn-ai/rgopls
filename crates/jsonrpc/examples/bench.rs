//! Times reading and writing the messages of an editing session, and
//! prints one line per case in the form of the `stopwatch` crate.
//!
//! The messages are a hover request of 141 bytes, a change notification
//! that carries a Go file of 1,500 functions, and a completion response
//! with 500 items. A `decode` case reads one message that is already in
//! memory, and its work is the bytes of the parameters or the result. A
//! `read` case reads a stream of 64 framed messages and decodes each, and
//! its work is the messages. An `encode` case writes one message with its
//! header, and its work is the bytes written. The `serve` case is one end
//! of a connection that reads a stream of 64 hover requests and answers
//! each with a result that is already JSON text, and its work is the
//! requests.
//!
//! `tools/gobench` is the same program for Go's `jsonrpc2`, with the same
//! messages and the same output.

use std::error::Error;
use std::fmt::{self, Write as _};
use std::hint::black_box;
use std::io;

use jsonrpc::{Conn, Frame, Message, Reader, Request, decode};

/// The messages in a stream.
const STREAM: usize = 64;

/// A request an editor sends on every pause of the cursor.
const HOVER: &str = r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///w/a.go"},"position":{"line":2,"character":5}}}"#;

/// What a server answers [`HOVER`] with.
const HOVERED: &str = r#"{"contents":{"kind":"markdown","value":"```go\nfunc F(x int) string\n```"},"range":{"start":{"line":2,"character":5},"end":{"line":2,"character":6}}}"#;

/// The notification an editor sends for an edit of a file with 1,500
/// functions, when it sends whole files.
fn change() -> Result<String, fmt::Error> {
    let mut source = String::from("package a\n\nimport \"fmt\"\n\n");
    for index in 0..1500 {
        writeln!(source, "func F{index}(x int) string {{")?;
        writeln!(
            source,
            "\treturn fmt.Sprintf(\"%d: %q\", x, \"v{index}\")\n}}\n"
        )?;
    }
    let mut text = String::from(
        r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///w/a.go","version":7},"contentChanges":[{"text":"#,
    );
    json::write_str(&mut text, &source);
    text.push_str("}]}}");
    Ok(text)
}

/// The response to a completion request, with 500 items.
fn list() -> Result<String, fmt::Error> {
    let mut text =
        String::from(r#"{"jsonrpc":"2.0","id":9,"result":{"isIncomplete":true,"items":["#);
    for index in 0..500 {
        if index > 0 {
            text.push(',');
        }
        write!(
            text,
            r#"{{"label":"Name{index}","kind":3,"detail":"func(x int) string","sortText":"{index:05}","filterText":"Name{index}","insertTextFormat":2,"textEdit":{{"range":{{"start":{{"line":10,"character":4}},"end":{{"line":10,"character":8}}}},"newText":"Name{index}(${{1:x}})"}}}}"#
        )?;
    }
    text.push_str("]}}");
    Ok(text)
}

/// The JSON text that `message` carries: its parameters or its result.
const fn payload<'a>(message: &Message<'a>) -> &'a [u8] {
    match message {
        Message::Call(call) => call.params,
        Message::Notification(note) => note.params,
        Message::Response(response) => response.result,
    }
}

/// Times the three operations on the message `text`.
fn measure(name: &str, text: &str) -> Result<(), Box<dyn Error>> {
    let body = text.as_bytes();
    stopwatch::report(&format!("decode/{name}"), || {
        decode(black_box(body)).map_or(0, |message| payload(&message).len())
    })?;
    let framed = format!("Content-Length: {}\r\n\r\n{text}", text.len());
    let stream = framed.repeat(STREAM);
    stopwatch::report(&format!("read/{name}"), || {
        let mut reader = Reader::new(black_box(stream.as_bytes()));
        let mut messages = 0;
        while let Ok(body) = reader.read() {
            messages += usize::from(decode(body).is_ok());
        }
        messages
    })?;
    let message = decode(body)?;
    let mut frame = Frame::new();
    stopwatch::report(&format!("encode/{name}"), || {
        frame.message(black_box(&message));
        frame
            .send(&mut io::sink())
            .map_or(0, |()| frame.bytes().len())
    })?;
    Ok(())
}

/// Times a connection that answers a stream of hover requests.
fn serve() -> Result<(), Box<dyn Error>> {
    let framed = format!("Content-Length: {}\r\n\r\n{HOVER}", HOVER.len());
    let stream = framed.repeat(STREAM);
    let conn = Conn::new(io::sink());
    let mut answered = 0;
    let mut answer = |request: &Request<'_>| {
        let Some(id) = &request.id else { return };
        let sent = conn.result(id, |out| out.push_str(HOVERED));
        answered += usize::from(sent.is_ok());
    };
    stopwatch::report("serve/hover", || {
        let mut reader = Reader::new(black_box(stream.as_bytes()));
        let mut requests = 0;
        while conn.receive(&mut reader, &mut answer).is_ok() {
            requests += 1;
        }
        requests
    })?;
    black_box(answered);
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    measure("hover", HOVER)?;
    serve()?;
    measure("change", &change()?)?;
    measure("list", &list()?)?;
    Ok(())
}
