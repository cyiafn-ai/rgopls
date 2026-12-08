//! Tests of the parts under the client: the head and the body of an
//! HTTP message, events, the stub and the log of a server.

use std::io::{Cursor, ErrorKind, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use crate::http::{Head, write_chunk};
use crate::sse::{self, Event};
use crate::{Script, Stub, watch};

/// What the stub answers the request `request` with.
fn raw(stub: &Stub, request: &str) -> String {
    let mut stream = TcpStream::connect(stub.address()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn the_stub_answers_as_the_sdks_server() {
    let stub = Stub::start(Script::default()).unwrap();
    let post = |target: &str, kind: &str| {
        let request = format!(
            "POST {target} HTTP/1.1\r\nContent-Type: {kind}\r\nContent-Length: 2\r\n\r\n{{}}"
        );
        raw(&stub, &request)
    };
    let refused = "Content-Length: 0\r\nConnection: close\r\n\r\n";
    assert_eq!(
        post("/?sessionid=other", "application/json"),
        format!("HTTP/1.1 404 Not Found\r\n{refused}")
    );
    assert_eq!(
        post("/?sessionid=stub", "text/plain"),
        format!("HTTP/1.1 415 Unsupported Media Type\r\n{refused}")
    );
    assert_eq!(stub.posted(Duration::ZERO), None);
    assert_eq!(
        post("/?sessionid=stub", "application/json"),
        format!("HTTP/1.1 202 Accepted\r\n{refused}")
    );
    assert_eq!(stub.posted(Duration::ZERO).unwrap(), b"{}");
    stub.send(b"one");
    stub.hang_up();
    let events = raw(&stub, "GET / HTTP/1.1\r\n\r\n");
    let head = "HTTP/1.1 200 OK\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\
                Content-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
    let chunks = "28\r\nevent: endpoint\ndata: /?sessionid=stub\n\n\r\n\
                  1a\r\nevent: message\ndata: one\n\n\r\n0\r\n\r\n";
    assert_eq!(events, format!("{head}{chunks}"));
    let refusing = Stub::start(Script {
        get: 500,
        posts: vec![0, 400],
        ..Script::default()
    })
    .unwrap();
    let answer = raw(&refusing, "GET / HTTP/1.1\r\n\r\n");
    assert_eq!(
        answer,
        format!("HTTP/1.1 500 Internal Server Error\r\n{refused}")
    );
}

#[test]
fn a_head_is_read_with_its_headers() {
    let text = "HTTP/1.1 404 Not Found\r\ncontent-length: 12\r\nX-Empty:\r\nA: b: c\n\r\nrest";
    let mut input = Cursor::new(text);
    let head = Head::read(&mut input).unwrap();
    assert_eq!(head.status(), "404 Not Found");
    assert_eq!(head.reason(), "Not Found");
    assert!(!head.succeeded());
    assert_eq!(head.content_length(), 12);
    assert_eq!(head.header("x-empty"), Some(""));
    assert_eq!(head.header("a"), Some("b: c"));
    assert_eq!(head.header("b"), None);
    let mut rest = String::new();
    input.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "rest");
}

#[test]
fn a_head_is_a_request_a_response_or_broken() {
    let head = |text: &str| Head::read(&mut Cursor::new(text.to_owned()));
    let request = head("POST /a?b HTTP/1.1\r\n\r\n").unwrap();
    assert_eq!(request.request(), Some(["POST", "/a?b"]));
    assert_eq!(request.content_length(), 0);
    for cut in [
        "HTTP/1.1 200 OK\r\n",
        "HTTP/1.1 200 OK",
        "HTTP/1.1 200 OK\r\nA: b",
    ] {
        assert_eq!(head(cut).unwrap_err().kind(), ErrorKind::UnexpectedEof);
    }
    let long = |length: usize| format!("GET / HTTP/1.1\r\nA: {}\r\n\r\n", "a".repeat(length));
    assert_eq!(
        head(&long(60_000)).unwrap().header("a").unwrap().len(),
        60_000
    );
    assert_eq!(
        head(&long(70_000)).unwrap_err().kind(),
        ErrorKind::UnexpectedEof
    );
    let odd = head("HTTP/1.1 200 OK\r\nno colon\r\n\r\n").unwrap_err();
    assert_eq!(odd.to_string(), "a header without a colon");
    let bare = head("nonsense\r\n\r\n").unwrap();
    assert_eq!(
        (bare.status(), bare.reason(), bare.request()),
        ("", "", None)
    );
    assert!(head("HTTP/1.1 204 No\r\n\r\n").unwrap().succeeded());
}

/// The body after the head in `message`, or why it cannot be read.
fn body(message: &str) -> Result<String, String> {
    let mut input = Cursor::new(message);
    let head = Head::read(&mut input).map_err(|error| error.to_string())?;
    let (mut body, mut reader) = (Vec::new(), head.body(input));
    // Three bytes at a time, so that a chunk is read in several pieces.
    let mut piece = [0; 3];
    loop {
        let count = reader.read(&mut piece);
        let count = count.map_err(|error| error.kind().to_string())?;
        if count == 0 {
            // The end stays the end.
            let again = reader.read(&mut piece);
            if again.map_err(|error| error.kind().to_string())? != 0 {
                return Err("more after the end".to_owned());
            }
            return Ok(String::from_utf8_lossy(&body).into_owned());
        }
        body.extend(piece.iter().take(count));
    }
}

#[test]
fn a_body_ends_where_its_head_says() {
    let chunked = "HTTP/1.1 200 OK\r\nTransfer-Encoding: Chunked\r\n\r\n";
    let sent =
        format!("{chunked}5\r\nhello\r\nB;x=y\r\n, big world\r\n0\r\nTrailer: a\r\n\r\nnext");
    assert_eq!(body(&sent).unwrap(), "hello, big world");
    assert_eq!(body(&format!("{chunked}0\r\n\r\n")).unwrap(), "");
    assert_eq!(
        body(&format!("{chunked}5\r\nhel")).unwrap_err(),
        "unexpected end of file"
    );
    assert_eq!(
        body(&format!("{chunked}5\r\nhello\r\n")).unwrap_err(),
        "unexpected end of file"
    );
    assert_eq!(
        body(&format!("{chunked}five\r\nhello\r\n")).unwrap_err(),
        "invalid data"
    );
    let sized = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello and more";
    assert_eq!(body(sized).unwrap(), "hello");
    let short = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhel";
    assert_eq!(body(short).unwrap_err(), "unexpected end of file");
    let open = "HTTP/1.1 200 OK\r\n\r\nto the end";
    assert_eq!(body(open).unwrap(), "to the end");
    let mut written = Vec::new();
    write_chunk(&mut written, b"0123456789abcdefg").unwrap();
    write_chunk(&mut written, b"").unwrap();
    assert_eq!(written, b"11\r\n0123456789abcdefg\r\n0\r\n\r\n");
    let again = format!("{chunked}{}", String::from_utf8(written).unwrap());
    assert_eq!(body(&again).unwrap(), "0123456789abcdefg");
}

/// The name and the data of each event of `stream`. An error that ends
/// the stream is last, under the name `error`.
fn events(stream: &str) -> Vec<[String; 2]> {
    let mut input = Cursor::new(stream);
    let mut events = Vec::new();
    loop {
        match sse::read_event(&mut input) {
            Ok(Some(Event { name, data })) => {
                events.push([name, String::from_utf8(data).unwrap()]);
            }
            Ok(None) => return events,
            Err(error) => {
                events.push(["error".to_owned(), error.to_string()]);
                return events;
            }
        }
    }
}

#[test]
fn events_are_read_as_the_sdk_reads_them() {
    let pair = |name: &str, data: &str| [name.to_owned(), data.to_owned()];
    let stream = "event: a\ndata: one\n\n\n: a comment\nunknown: x\ndata:two\r\ndata:  three \r\n\r\n\
                  id: 7\n\nretry:\n\nretry: 5\n\nevent:  last  \ndata: at the end";
    let want = vec![
        pair("a", "one"),
        pair("", "two\nthree"),
        pair("", ""),
        pair("", ""),
        pair("last", "at the end"),
    ];
    assert_eq!(events(stream), want);
    assert_eq!(events(""), [[""; 2]; 0]);
    assert_eq!(events("data: a\n\n"), [pair("", "a")]);
    let broken = events("event: a\n\nno colon\n\nevent: b\n\n");
    let error = pair("error", "malformed line in SSE stream: \"no colon\"");
    assert_eq!(broken, [pair("a", ""), error]);
    let error = pair("error", "malformed line in SSE stream: \" \"");
    assert_eq!(events(" \n"), [error]);
    assert_eq!(
        sse::encode("message", b"{}"),
        b"event: message\ndata: {}\n\n"
    );
}

#[test]
fn the_address_a_server_logs_is_found() {
    let log = "starting\nmcp.go:71: Gopls MCP server: listening on 127.0.0.1:4567\n\
               more\nGopls MCP server: listening on [::1]:8 \nGopls MCP server: exiting\n";
    let addresses = watch(Cursor::new(log));
    let found: Vec<String> = addresses.iter().collect();
    assert_eq!(found, ["127.0.0.1:4567", "[::1]:8"]);
    assert_eq!(watch(Cursor::new("")).iter().count(), 0);
}

#[test]
fn a_dropped_stub_stops_listening() {
    let stub = Stub::start(Script::default()).unwrap();
    let address = stub.address().to_owned();
    drop(stub);
    // The port is free again once the stub has let go of it.
    let started = Instant::now();
    while TcpListener::bind(&address).is_err() {
        assert!(started.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(5));
    }
}
