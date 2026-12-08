//! Scripted exchanges over a connection: the comparison with Go's `conn`.
//!
//! A script has one step a line. `call METHOD [PARAMS]` and
//! `notify METHOD [PARAMS]` are what this end sends, `in BODY` is a framed
//! message that arrives, and `raw "BYTES"` is bytes that arrive before
//! the input ends. `../../tools/gofixtures/talk.go` runs the same scripts
//! on Go's connection, with a handler that answers by method as
//! [`answer`] does here.

use std::io::Write;
use std::time::Duration;

use gosyntax::literal::{quote, quote_bytes, unquote_bytes};

use super::super::frame::copy;
use super::super::{CallError, Conn, Pending, Reader, Request, ResponseError};
use super::failure;

/// Answers a request by its method, as the handler of the recorder does.
fn answer<W: Write>(conn: &Conn<W>, request: &Request<'_>) {
    let params = request.params;
    let echo = || {
        if let Some(id) = &request.id {
            conn.result(id, copy(params)).unwrap();
        }
    };
    let fail = |error: &ResponseError<'_>| {
        if let Some(id) = &request.id {
            conn.error(id, error).unwrap();
        }
    };
    match &*request.method {
        "echo" => echo(),
        "fail" => fail(&ResponseError::new(0, "it failed")),
        "wire" => fail(&ResponseError {
            data: params.into(),
            ..ResponseError::new(7, "wire")
        }),
        "wrapped" => fail(&ResponseError::new(
            -32602,
            "JSON RPC invalid params: detail",
        )),
        "quiet" => {}
        "twice" => {
            echo();
            fail(&ResponseError::new(0, "again"));
        }
        "tell" => {
            conn.notify("told", copy(params)).unwrap();
            echo();
        }
        other => fail(&ResponseError::method_not_found(other)),
    }
}

/// The text before the first space of `line`, and the text after it.
fn cut(line: &[u8]) -> (&[u8], &[u8]) {
    let mut parts = line.splitn(2, |&byte| byte == b' ');
    let before = parts.next().unwrap_or_default();
    (before, parts.next().unwrap_or_default())
}

/// How a call ended, in the form that the recorder writes for Go. A call
/// that Go leaves waiting when the connection ends is closed here. The
/// script is over, so an answer that is not there will not come.
fn ended(call: Result<Pending<'_>, CallError>) -> String {
    let ended = match call.map(|call| call.wait_for(Duration::ZERO)) {
        Ok(None) => return "call waiting\n".into(),
        Ok(Some(ended)) => ended,
        Err(error) => Err(error),
    };
    match ended {
        Ok(result) => format!("call ok {}\n", quote_bytes(&result)),
        Err(CallError::Refused(error)) => format!("call error {}\n", failure(&error)),
        Err(CallError::Closed) => "call pending\n".into(),
        Err(CallError::Send(error)) => panic!("{error}"),
    }
}

/// The answer for a script in the form that `tools/gofixtures` writes for
/// Go with `-talks`: the bytes this end sent, a line for each of its
/// calls, and the error that ended the connection.
fn talk(script: &[u8]) -> String {
    let text = |bytes| str::from_utf8(bytes).unwrap();
    let mut out = Vec::new();
    let conn = Conn::new(&mut out);
    let handler = |request: &Request<'_>| answer(&conn, request);
    let mut calls = Vec::new();
    let mut end = None;
    for line in script.split(|&byte| byte == b'\n') {
        let (verb, rest) = cut(line);
        let (method, params) = cut(rest);
        end = match verb {
            b"call" => {
                calls.push(conn.begin(text(method), copy(params)));
                None
            }
            b"notify" => {
                conn.notify(text(method), copy(params)).unwrap();
                None
            }
            b"in" => {
                let header = format!("Content-Length: {}\r\n\r\n", rest.len());
                let framed = [header.as_bytes(), rest].concat();
                conn.receive(&mut Reader::new(&*framed), handler).err()
            }
            b"raw" => conn
                .serve(&mut Reader::new(&*unquote_bytes(rest).unwrap()), handler)
                .err(),
            _ => None,
        };
        if end.is_some() {
            break;
        }
    }
    let end = end.unwrap_or_else(|| {
        conn.serve(&mut Reader::new(b"".as_slice()), handler)
            .unwrap_err()
    });
    conn.close();
    let ended: String = calls.into_iter().map(ended).collect();
    drop(conn);
    let (out, end) = (quote_bytes(&out), quote(&end.to_string()));
    format!("out {out}\n{ended}end {end}")
}

/// Every seed of the recorder gets the answer Go gave. The file is written
/// by `tools/gofixtures` with `-talks -seeds`.
#[test]
fn the_seeds_get_the_answers_of_go() {
    let recorded = include_bytes!("talks.tsv");
    assert_eq!(recorded::compare(recorded, talk), Ok(34));
}

/// With `JSONRPC_TALKS` naming the file that `tools/gofixtures` writes
/// with `-talks`, every script there gets the answer Go gave.
#[test]
fn talks_agree_with_go() {
    let count = recorded::compare_file("JSONRPC_TALKS", talk).unwrap();
    assert!(count.is_none_or(|count| count > 40_000), "{count:?}");
}
