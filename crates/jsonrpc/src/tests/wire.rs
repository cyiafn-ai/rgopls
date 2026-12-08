//! The tests of Go's `wire_test.go`, and tests of what the recorded
//! answers cannot show: the header a frame writes, the reuse of a frame
//! and a reader, and input that fails.

use std::io::{self, BufRead, BufReader, BufWriter, Read};

use super::super::{Frame, Id, Message, ReadError, Reader, ResponseError, decode};

/// An id of Go's `wireIDTestData` with its JSON text and its two printed
/// forms.
struct IdCase {
    id: Id<'static>,
    encoded: &'static str,
    plain: &'static str,
    quoted: &'static str,
}

fn id_cases() -> [IdCase; 3] {
    let case = |id, encoded, plain, quoted| IdCase {
        id,
        encoded,
        plain,
        quoted,
    };
    [
        case(Id::name(""), "0", "0", "#0"),
        case(Id::number(43), "43", "43", "#43"),
        case(Id::name("life"), "\"life\"", "life", "\"life\""),
    ]
}

/// The body a frame writes for the result `null` of the call `id`.
fn result_body(id: &Id<'_>) -> String {
    let mut frame = Frame::new();
    frame.result(id, |_| {});
    String::from_utf8_lossy(frame.body()).into_owned()
}

#[test]
fn an_id_prints_as_go_formats_it() {
    for case in id_cases() {
        assert_eq!(case.id.to_string(), case.plain);
        assert_eq!(case.id.quoted().to_string(), case.quoted);
    }
}

#[test]
fn an_id_is_written_as_go_encodes_it() {
    for case in id_cases() {
        let expected = format!(
            "{{\"jsonrpc\":\"2.0\",\"result\":null,\"id\":{}}}",
            case.encoded
        );
        assert_eq!(result_body(&case.id), expected);
    }
}

#[test]
fn an_id_is_read_as_go_decodes_it() {
    for case in id_cases() {
        let body = format!("{{\"id\":{}}}", case.encoded);
        let Ok(Message::Response(response)) = decode(body.as_bytes()) else {
            panic!("{body} is no response");
        };
        assert_eq!(response.id, case.id);
    }
}

#[test]
fn an_id_knows_what_it_is() {
    assert_eq!(Id::number(-7).as_number(), Some(-7));
    assert_eq!(Id::number(-7).as_name(), None);
    assert_eq!(Id::name("x").as_name(), Some("x"));
    assert_eq!(Id::name("x").as_number(), None);
    assert_eq!(Id::name(""), Id::number(0));
    let text = String::from("borrowed");
    let owned = Id::name(text.as_str()).into_owned();
    assert_eq!(owned, Id::name("borrowed"));
    assert_eq!(Id::number(5).into_owned(), Id::number(5));
}

/// Go's `TestErrorEncode` and `TestErrorResponse`: an error has a code
/// and a message even when they are zero and empty, and a response with
/// an error has no result.
#[test]
fn an_error_response_is_written_as_go_encodes_it() {
    let mut frame = Frame::new();
    frame.error(&Id::number(0), &ResponseError::default());
    let empty = "{\"jsonrpc\":\"2.0\",\"error\":{\"code\":0,\"message\":\"\"},\"id\":0}";
    assert_eq!(frame.body(), empty.as_bytes());
    let error = ResponseError {
        code: 0,
        message: "computing fix edits".into(),
        data: b"",
    };
    frame.error(&Id::number(3), &error);
    let expected = "{\"jsonrpc\":\"2.0\",\"error\":{\"code\":0,\
        \"message\":\"computing fix edits\"},\"id\":3}";
    assert_eq!(frame.body(), expected.as_bytes());
}

#[test]
fn a_frame_puts_the_length_of_the_body_in_front() {
    let mut frame = Frame::new();
    assert_eq!(frame.bytes(), b"");
    assert_eq!(frame.body(), b"");
    frame.notification("exit", |_| {});
    let body = "{\"jsonrpc\":\"2.0\",\"method\":\"exit\",\"params\":null}";
    assert_eq!(frame.body(), body.as_bytes());
    let framed = format!("Content-Length: {}\r\n\r\n{body}", body.len());
    assert_eq!(frame.bytes(), framed.as_bytes());
    // A body of over a thousand bytes has a longer header.
    let long = "x".repeat(2000);
    frame.call(&Id::name("a<b"), "m/n", |out| json::write_str(out, &long));
    let body = format!(
        "{{\"jsonrpc\":\"2.0\",\"method\":\"m/n\",\"params\":\"{long}\",\"id\":\"a\\u003cb\"}}"
    );
    let framed = format!("Content-Length: {}\r\n\r\n{body}", body.len());
    assert_eq!(frame.bytes(), framed.as_bytes());
    frame.result(&Id::number(1), |out| out.push_str("[1,2]"));
    assert_eq!(
        frame.bytes(),
        b"Content-Length: 39\r\n\r\n{\"jsonrpc\":\"2.0\",\"result\":[1,2],\"id\":1}"
    );
}

/// What a frame writes can be read back, also when the reader gets the
/// bytes a few at a time, and the frames that follow are found.
#[test]
fn what_frames_write_a_reader_reads() {
    let mut wire = Vec::new();
    let mut frame = Frame::new();
    let sizes = [0, 1, 100, 5000, 3 << 20, 7];
    for (number, size) in (0..).zip(sizes) {
        let text = "y".repeat(size);
        frame.call(&Id::number(number), "echo", |out| {
            json::write_str(out, &text);
        });
        frame.send(&mut wire).unwrap();
    }
    let mut reader = Reader::new(BufReader::with_capacity(5, wire.as_slice()));
    for (number, size) in (0..).zip(sizes) {
        let body = reader.read().unwrap();
        let Ok(Message::Call(call)) = decode(body) else {
            panic!("message {number} is no call");
        };
        assert_eq!(call.id, Id::number(number));
        assert_eq!(call.method, "echo");
        assert_eq!(call.params.len(), size + 2);
    }
    assert!(matches!(reader.read(), Err(ReadError::Closed)));
}

/// Sending flushes, so a message does not wait in a buffer for the next.
#[test]
fn a_frame_that_is_sent_is_flushed() {
    let mut frame = Frame::new();
    frame.notification("exit", |_| {});
    let mut out = BufWriter::with_capacity(1 << 10, Vec::new());
    frame.send(&mut out).unwrap();
    assert_eq!(out.buffer(), b"");
    assert_eq!(out.get_ref().as_slice(), frame.bytes());
}

/// Input that gives `bytes` and then fails.
struct Failing<'a> {
    bytes: &'a [u8],
}

impl Read for Failing<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.bytes.is_empty() {
            return Err(io::Error::other("the pipe broke"));
        }
        self.bytes.read(buf)
    }
}

impl BufRead for Failing<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.bytes.is_empty() {
            return Err(io::Error::other("the pipe broke"));
        }
        Ok(self.bytes)
    }

    fn consume(&mut self, amount: usize) {
        BufRead::consume(&mut self.bytes, amount);
    }
}

#[test]
fn input_that_fails_is_reported_with_its_error() {
    let mut reader = Reader::new(Failing {
        bytes: b"Content-Le",
    });
    let error = reader.read().unwrap_err();
    assert!(matches!(error, ReadError::Header(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "failed reading header line: the pipe broke"
    );
    let mut reader = Reader::new(Failing {
        bytes: b"Content-Length: 9\r\n\r\n{\"id\"",
    });
    let error = reader.read().unwrap_err();
    assert!(matches!(error, ReadError::Body(_)), "{error:?}");
    assert_eq!(error.to_string(), "the pipe broke");
}

/// A `Content-Length` that is not UTF-8 prints with U+FFFD, and the error
/// holds the bytes.
#[test]
fn a_length_that_is_not_text_is_kept_as_bytes() {
    let mut reader = Reader::new(b"Content-Length: 8\xff\r\n\r\n".as_slice());
    let error = reader.read().unwrap_err();
    assert!(matches!(&error, ReadError::Length(value) if **value == *b"8\xff"));
    let shown = format!(
        "failed parsing Content-Length: 8{}",
        char::REPLACEMENT_CHARACTER
    );
    assert_eq!(error.to_string(), shown);
}

/// A message with parts that are not UTF-8 is written with one U+FFFD
/// for each such byte, as Go writes a string, so that a frame always
/// holds text.
#[test]
fn a_message_is_written_again_as_text() {
    let mark = char::REPLACEMENT_CHARACTER;
    let cases = [
        (
            b"{\"id\":1,\"error\":{\"code\":7,\"message\":\"m\",\"data\":\"\xe2\x82\"},\"result\":1}"
                .as_slice(),
            format!(
                "{{\"jsonrpc\":\"2.0\",\"error\":{{\"code\":7,\"message\":\"m\",\
                 \"data\":\"{mark}{mark}\"}},\"id\":1}}"
            ),
        ),
        (
            b"{\"method\":\"m\",\"params\":[\"\xe2\x82\"]}".as_slice(),
            format!("{{\"jsonrpc\":\"2.0\",\"method\":\"m\",\"params\":[\"{mark}{mark}\"]}}"),
        ),
    ];
    let mut frame = Frame::new();
    for (body, expected) in cases {
        frame.message(&decode(body).unwrap());
        assert_eq!(frame.body(), expected.as_bytes());
    }
}
