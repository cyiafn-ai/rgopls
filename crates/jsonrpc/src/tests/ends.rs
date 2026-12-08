//! Go's `jsonrpc2_test.go` (`TestCall`): two ends that call each other
//! over pipes, each served by a thread of its own. And what the scripts
//! of `talks.rs` cannot show, because Go has no answer for it: waiting
//! with a limit, and calls on an end that has closed.

use std::io::{self, BufReader, PipeReader, PipeWriter, Write};
use std::mem;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::super::{CallError, Conn, Id, Outcome, Reader, Request, ResponseError, Stop};

/// The calls of Go's `callTests`: the method, the parameters and the
/// result expected.
const CALLS: [[&str; 3]; 4] = [
    ["no_args", "", "true"],
    ["one_string", "\"fish\"", "\"got:fish\""],
    ["one_number", "10", "\"got:10\""],
    ["join", "[\"a\",\"b\",\"c\"]", "\"a/b/c\""],
];

/// The result of Go's `testHandler` for a call, if the parameters fit
/// the method.
fn result(method: &str, params: &[u8]) -> Option<String> {
    if method == "no_args" {
        return params.is_empty().then(|| "true".into());
    }
    let params = json::parse(params).ok()?;
    let text = match method {
        "one_string" => format!("got:{}", params.as_str()?),
        "one_number" => format!("got:{}", params.as_i64()?),
        "join" => {
            let parts = params.as_array()?.iter().map(json::Value::as_str);
            parts.collect::<Option<Vec<_>>>()?.join("/")
        }
        _ => return None,
    };
    Some(json::to_string(&json::Value::String(text.into())))
}

/// Go's `testHandler`. A notification closes the end.
fn handle<W: Write>(conn: &Conn<W>, request: &Request<'_>) {
    let Some(id) = &request.id else {
        return conn.close();
    };
    let sent = result(&request.method, request.params).map_or_else(
        || conn.error(id, &ResponseError::method_not_found(&request.method)),
        |result| conn.result(id, |out| out.push_str(&result)),
    );
    sent.unwrap();
}

/// A pipe that a test can close while an end still writes to it. A write
/// stays in `held` until the end flushes.
#[derive(Clone, Default)]
struct Shut {
    pipe: Arc<Mutex<Option<PipeWriter>>>,
    held: Vec<u8>,
}

impl Write for Shut {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.held.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let held = mem::take(&mut self.held);
        let Ok(mut pipe) = self.pipe.lock() else {
            return Err(io::Error::other("a test failed with the pipe locked"));
        };
        let closed = || Err(io::ErrorKind::BrokenPipe.into());
        let sent = pipe
            .as_mut()
            .map_or_else(closed, |pipe| pipe.write_all(&held));
        drop(pipe);
        sent
    }
}

/// A pipe: where to read from it, and where to write to it.
fn pipe() -> (BufReader<PipeReader>, Shut) {
    let (reader, writer) = io::pipe().unwrap();
    let pipe = Arc::new(Mutex::new(Some(writer)));
    let held = Vec::new();
    (BufReader::new(reader), Shut { pipe, held })
}

/// Serves `end` with [`handle`] until its input ends.
fn serve(end: &Conn<Shut>, from: BufReader<PipeReader>) -> Result<(), Stop> {
    end.serve(&mut Reader::new(from), |request| handle(end, request))
}

/// How a call on `end` ended, or nothing if it has not after three seconds.
/// A call that waited for ever would hang the test instead of failing it.
fn ask(end: &Conn<Shut>, method: &str, params: &str) -> Option<Outcome> {
    let call = end.begin(method, |out| out.push_str(params)).ok()?;
    call.wait_for(Duration::from_secs(3))
}

#[test]
fn two_ends_call_each_other() {
    let ((first_in, to_first), (second_in, to_second)) = (pipe(), pipe());
    let (first, second) = (Conn::new(to_second.clone()), Conn::new(to_first.clone()));
    let ends = [&first, &second];
    let (results, unknown, served) = thread::scope(|scope| {
        let served = [
            scope.spawn(|| serve(&first, first_in)),
            scope.spawn(|| serve(&second, second_in)),
        ];
        let asked = CALLS.map(|[method, params, _]| ends.map(|end| ask(end, method, params)));
        let unknown = ask(&first, "unknown", "");
        // The end of its input stops an end, whatever went wrong before.
        for pipe in [to_first, to_second] {
            pipe.pipe.lock().unwrap().take();
        }
        (asked, unknown, served.map(|end| end.join().unwrap()))
    });
    for ([_, _, expected], results) in CALLS.into_iter().zip(results) {
        for result in results {
            let result = result.unwrap().unwrap();
            assert_eq!(String::from_utf8(result).unwrap(), expected);
        }
    }
    let Some(Err(error @ CallError::Refused(_))) = unknown else {
        panic!("an unknown method is not refused: {unknown:?}");
    };
    assert_eq!(error.to_string(), "JSON RPC method not found: \"unknown\"");
    let CallError::Refused(error) = error else {
        return;
    };
    assert_eq!(error.code, ResponseError::METHOD_NOT_FOUND);
    for end in served {
        let stop = end.unwrap_err().to_string();
        assert_eq!(stop, "failed reading header line: EOF");
    }
}

/// gopls ends a connection from the handler of `exit`.
#[test]
fn an_end_that_its_handler_closes_reads_no_further() {
    let note = "Content-Length: 32\r\n\r\n{\"jsonrpc\":\"2.0\",\"method\":\"bye\"}";
    let stream = note.repeat(2);
    let conn = Conn::new(Vec::new());
    let mut handled = 0;
    let served = conn.serve(&mut Reader::new(stream.as_bytes()), |request| {
        handled += 1;
        handle(&conn, request);
    });
    served.unwrap();
    assert_eq!(handled, 1);
}

/// When reading stops, no answer can come, so the calls stop waiting.
#[test]
fn an_end_that_stops_reading_closes() {
    let conn = Conn::new(Vec::new());
    let call = conn.begin("early", |_| ()).unwrap();
    let served = conn.serve(&mut Reader::new(b"".as_slice()), |_| ());
    assert_eq!(
        served.unwrap_err().to_string(),
        "failed reading header line: EOF"
    );
    let ended = call.wait_for(Duration::ZERO);
    assert!(matches!(ended, Some(Err(CallError::Closed))), "{ended:?}");
}

/// An editor waits for each message, so none may stay in a buffer.
#[test]
fn every_message_is_flushed() {
    let (mut from, to) = pipe();
    let conn = Conn::new(to.clone());
    conn.notify("a", |_| ()).unwrap();
    conn.result(&Id::number(1), |_| ()).unwrap();
    to.pipe.lock().unwrap().take();
    let mut reader = Reader::new(&mut from);
    assert_eq!(reader.read().unwrap().len(), 44);
    assert_eq!(reader.read().unwrap().len(), 38);
}

#[test]
fn a_wait_with_a_limit_ends_without_the_answer() {
    let conn = Conn::new(Vec::new());
    let call = conn.begin("slow", |_| ()).unwrap();
    assert!(call.wait_for(Duration::from_millis(1)).is_none());
    let response = b"Content-Length: 36\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":[]}";
    let mut reader = Reader::new(response.as_slice());
    conn.receive(&mut reader, |_| panic!("a response is no request"))
        .unwrap();
    let result = call.wait_for(Duration::ZERO).unwrap().unwrap();
    assert_eq!(result, b"[]");
}

#[test]
fn an_end_that_has_closed_refuses_calls_and_still_sends() {
    let conn = Conn::new(Vec::new());
    let call = conn.begin("early", |_| ()).unwrap();
    conn.close();
    let ended = call.wait_for(Duration::ZERO);
    assert!(matches!(ended, Some(Err(CallError::Closed))), "{ended:?}");
    let late = conn.begin("late", |_| ()).map(|call| call.id());
    assert!(matches!(late, Err(CallError::Closed)), "{late:?}");
    assert_eq!(
        late.unwrap_err().to_string(),
        "the connection ended before the answer"
    );
    conn.notify("exit", |_| ()).unwrap();
    let mut reader = Reader::new(b"".as_slice());
    let served = conn.serve(&mut reader, |_| panic!("nothing was read"));
    served.unwrap();
}

/// A writer that fails.
struct Broken;

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("the pipe broke"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_call_that_cannot_be_sent_fails_with_the_error_of_the_writer() {
    let conn = Conn::new(Broken);
    let error = conn.call("any", |_| ()).unwrap_err();
    assert!(matches!(error, CallError::Send(_)), "{error:?}");
    assert_eq!(error.to_string(), "the pipe broke");
    assert_eq!(
        conn.notify("any", |_| ()).unwrap_err().to_string(),
        "the pipe broke"
    );
}
