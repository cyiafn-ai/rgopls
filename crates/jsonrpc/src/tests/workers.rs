//! The queue with threads: one reads, others handle. `queues.rs` shows
//! on one thread that the queue does what gopls does. This shows what
//! only threads can: a thread that waits for its turn is woken, a
//! handler sees its call cancelled while it runs, and a request that
//! was released runs beside the next one.
//!
//! No test waits without a limit. The threads are not joined, so that a
//! queue that never wakes one fails a test instead of hanging it.

use std::io::{self, BufReader};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use super::super::{CallError, Conn, Job, Queue, Reader, Reply, ResponseError};
use super::framed;
use recorded::Wire;

/// How long a test waits for what must happen.
const LIMIT: Duration = Duration::from_secs(3);

/// A server end, its queue, and what the end sends.
struct Server {
    conn: Arc<Conn<Wire>>,
    queue: Arc<Queue>,
    sent: Receiver<Vec<u8>>,
}

impl Server {
    fn new() -> Self {
        let (wire, sent) = Wire::new();
        let conn = Arc::new(Conn::new(wire));
        let queue = Arc::new(Queue::new());
        Self { conn, queue, sent }
    }

    /// The message `body` arrives, as the thread that reads sees it.
    fn arrive(&self, body: &str) -> io::Result<()> {
        let mut accepted = Ok(());
        let framed = framed(body.as_bytes());
        let read = self.conn.receive(&mut Reader::new(&*framed), |request| {
            accepted = self.queue.accept(&self.conn, request);
        });
        read.map_err(io::Error::other)?;
        accepted
    }

    /// Starts a thread that handles requests with `handler` until the
    /// queue closes, and returns where it reports how that ended. A
    /// request that was cancelled before its turn is answered as gopls's
    /// `protocol.ServerHandler` answers it, and `handler` does not see
    /// it.
    fn work<H>(&self, mut handler: H) -> Receiver<io::Result<()>>
    where
        H: FnMut(&mut Job) -> Reply + Send + 'static,
    {
        let (conn, queue) = (Arc::clone(&self.conn), Arc::clone(&self.queue));
        let (report, ended) = mpsc::channel();
        let served = move |job: &mut Job| {
            if job.is_cancelled() {
                return Some(Err(ResponseError::cancelled()));
            }
            Some(handler(job))
        };
        thread::spawn(move || report.send(queue.work(&conn, served)));
        ended
    }

    /// The body of the next message the end sends.
    fn sent(&self) -> String {
        let frame = self.sent.recv_timeout(LIMIT).expect("no message was sent");
        let text = String::from_utf8(frame).unwrap();
        let (_, body) = text.split_once("\r\n\r\n").unwrap();
        body.into()
    }
}

/// A call of `method` with the id `id`.
fn call(id: u8, method: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}"}}"#)
}

/// A notification that cancels the call `id`.
fn cancel(id: u8) -> String {
    format!(r#"{{"jsonrpc":"2.0","method":"$/cancelRequest","params":{{"id":{id}}}}}"#)
}

/// The result `result` for the call `id`, as it is sent.
fn result(id: u8, result: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","result":{result},"id":{id}}}"#)
}

/// The answer to the call `id` when it was cancelled.
fn cancelled(id: u8) -> String {
    let error = r#"{"code":-32800,"message":"JSON RPC cancelled"}"#;
    format!(r#"{{"jsonrpc":"2.0","error":{error},"id":{id}}}"#)
}

/// A handler that answers with the method, and for the method `hold`
/// first tells `held` and waits for `go`.
fn holding(held: Sender<()>, go: Receiver<()>) -> impl FnMut(&mut Job) -> Reply {
    move |job| {
        if job.method() == "hold" {
            held.send(()).unwrap();
            go.recv_timeout(LIMIT).unwrap();
        }
        Ok(format!("\"{}\"", job.method()))
    }
}

#[test]
fn requests_are_answered_in_order_and_a_cancelled_one_is_not_handled() {
    let server = Server::new();
    let ((held, holds), (go, gone)) = (mpsc::channel(), mpsc::channel());
    let (saw, seen) = mpsc::channel();
    let mut handler = holding(held, gone);
    let ended = server.work(move |job| {
        saw.send(job.method().to_owned()).unwrap();
        handler(job)
    });
    for body in [call(1, "hold"), call(2, "never"), call(3, "last")] {
        server.arrive(&body).unwrap();
    }
    holds.recv_timeout(LIMIT).unwrap();
    server.arrive(&cancel(2)).unwrap();
    // Nothing is answered while the first request is held.
    let nothing = server.sent.recv_timeout(Duration::from_millis(50));
    assert_eq!(nothing, Err(RecvTimeoutError::Timeout));
    go.send(()).unwrap();
    let sent = [server.sent(), server.sent(), server.sent()];
    assert_eq!(
        sent,
        [result(1, "\"hold\""), cancelled(2), result(3, "\"last\"")]
    );
    server.queue.close();
    ended.recv_timeout(LIMIT).unwrap().unwrap();
    assert_eq!(seen.try_iter().collect::<Vec<_>>(), ["hold", "last"]);
}

#[test]
fn a_handler_sees_its_call_cancelled_while_it_runs() {
    let server = Server::new();
    let (started, starts) = mpsc::channel();
    let _ended = server.work(move |job| {
        started.send(job.is_cancelled()).unwrap();
        let begun = Instant::now();
        while job.id().is_some() && !job.is_cancelled() && begun.elapsed() < LIMIT {
            thread::yield_now();
        }
        Ok("true".into())
    });
    server.arrive(&call(1, "spin")).unwrap();
    assert_eq!(starts.recv_timeout(LIMIT), Ok(false));
    server.arrive(&cancel(1)).unwrap();
    assert_eq!(server.sent(), cancelled(1));
    // A notification gets no answer. The call behind it shows that its
    // handler has ended.
    server
        .arrive(r#"{"jsonrpc":"2.0","method":"spin"}"#)
        .unwrap();
    assert_eq!(starts.recv_timeout(LIMIT), Ok(false));
    server.arrive(&call(2, "spin")).unwrap();
    server.arrive(&cancel(2)).unwrap();
    assert_eq!(server.sent(), cancelled(2));
}

#[test]
fn a_released_request_runs_beside_the_next_one() {
    let server = Server::new();
    let ((held, holds), (go, gone)) = (mpsc::channel(), mpsc::channel());
    let queue = Arc::clone(&server.queue);
    let mut handler = holding(held, gone);
    let _first = server.work(move |job| {
        queue.release(job);
        // Releasing twice is releasing once.
        queue.release(job);
        handler(job)
    });
    server.arrive(&call(1, "hold")).unwrap();
    holds.recv_timeout(LIMIT).unwrap();
    // A second thread takes what the first has let go of.
    let _second = server.work(|job| Ok(format!("\"{}\"", job.method())));
    server.arrive(&call(2, "quick")).unwrap();
    assert_eq!(server.sent(), result(2, "\"quick\""));
    go.send(()).unwrap();
    assert_eq!(server.sent(), result(1, "\"hold\""));
    // The first thread goes on with the queue after its long request.
    server.arrive(&call(3, "again")).unwrap();
    assert_eq!(server.sent(), result(3, "\"again\""));
}

#[test]
fn a_thread_waits_for_its_turn_no_longer_than_asked() {
    let server = Server::new();
    let begun = Instant::now();
    let nothing = server.queue.next_within(Duration::from_millis(20));
    assert!(nothing.is_none() && begun.elapsed() < LIMIT);
    server.arrive(&call(1, "first")).unwrap();
    server.arrive(&call(2, "second")).unwrap();
    let first = server.queue.next_within(LIMIT).unwrap();
    assert_eq!(
        (
            first.method(),
            first.params(),
            first.id().unwrap().as_number()
        ),
        ("first", b"".as_slice(), Some(1))
    );
    // The second request waits for the first to be answered.
    assert!(
        server
            .queue
            .next_within(Duration::from_millis(20))
            .is_none()
    );
    let (queue, conn) = (Arc::clone(&server.queue), Arc::clone(&server.conn));
    let (took, taken) = mpsc::channel();
    thread::spawn(move || took.send(queue.next_within(LIMIT).map(|job| job.method().to_owned())));
    thread::sleep(Duration::from_millis(20));
    server
        .queue
        .finish(&conn, first, Ok(String::new()))
        .unwrap();
    assert_eq!(
        taken.recv_timeout(LIMIT).unwrap().as_deref(),
        Some("second")
    );
    assert_eq!(server.sent(), result(1, "null"));
}

#[test]
fn a_closed_queue_hands_out_nothing() {
    let server = Server::new();
    let ended = [(); 2].map(|()| server.work(|_| Ok(String::new())));
    thread::sleep(Duration::from_millis(20));
    server.queue.close();
    // Every thread that waited is told.
    for ended in ended {
        ended.recv_timeout(LIMIT).unwrap().unwrap();
    }
    // A request that arrives later stays where it is.
    server.arrive(&call(1, "late")).unwrap();
    assert!(server.queue.next().is_none());
    assert!(server.queue.next_within(LIMIT).is_none());
    assert_eq!(server.sent.try_recv(), Err(TryRecvError::Empty));
}

/// gopls's `exit` ends the server without an answer, and nothing that
/// waits behind it is handled.
#[test]
fn a_handler_that_returns_nothing_ends_the_work() {
    let server = Server::new();
    for body in [call(1, "first"), call(2, "exit"), call(3, "never")] {
        server.arrive(&body).unwrap();
    }
    let (conn, queue) = (Arc::clone(&server.conn), Arc::clone(&server.queue));
    let (ended, work) = mpsc::channel();
    thread::spawn(move || {
        let handle = |job: &mut Job| (job.method() != "exit").then(|| Ok("1".into()));
        ended.send(queue.work(&conn, handle).map_err(|error| error.kind()))
    });
    assert_eq!(work.recv_timeout(LIMIT), Ok(Ok(())));
    let queue = &server.queue;
    assert_eq!(server.sent(), result(1, "1"));
    assert_eq!(server.sent.try_recv(), Err(TryRecvError::Empty));
    // The turn stays taken.
    assert!(queue.next_within(Duration::from_millis(20)).is_none());
}

#[test]
fn a_writer_that_fails_stops_the_work() {
    let server = Server::new();
    server.arrive(&call(1, "lost")).unwrap();
    let (wire, gone) = Wire::new();
    drop(gone);
    let broken = Conn::new(wire);
    let work = server.queue.work(&broken, |_| Some(Ok(String::new())));
    assert_eq!(work.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
    // The answer to a `$/cancelRequest` that is a call fails the same
    // way, and a notification has no answer to fail.
    let asked = r#"{"jsonrpc":"2.0","id":2,"method":"$/cancelRequest","params":{"id":1}}"#;
    for (body, fails) in [(asked, true), (&*cancel(1), false)] {
        let mut accepted = Ok(());
        let read = broken.receive(&mut Reader::new(&*framed(body.as_bytes())), |request| {
            accepted = server.queue.accept(&broken, request);
        });
        read.unwrap();
        let kind = accepted.map_err(|error| error.kind());
        assert_eq!(kind.is_err(), fails, "{body}");
    }
    assert_eq!(server.sent.try_recv(), Err(TryRecvError::Empty));
}

/// The `Hover` of gopls's `WaitableServer`: it tells `started`, waits to
/// be cancelled, and gives up with an error of its own.
fn hover(started: &Sender<()>, job: &Job) -> Reply {
    let begun = Instant::now();
    let told = started.send(()).is_ok();
    while told && !job.is_cancelled() && begun.elapsed() < LIMIT {
        thread::yield_now();
    }
    if job.is_cancelled() {
        return Err(ResponseError::new(0, "cancelled hover"));
    }
    Ok("{}".into())
}

/// gopls's `TestRequestCancellation` (`lsprpc_test.go`) without its
/// forwarder: a client calls a server whose handler waits, cancels the
/// call once the handler has started, and gets the error the handler
/// gave up with.
#[test]
fn a_client_cancels_a_call_that_a_server_is_handling() {
    let ((server_in, to_server), (client_in, to_client)) =
        (io::pipe().unwrap(), io::pipe().unwrap());
    let (client, server) = (
        Arc::new(Conn::new(to_server)),
        Arc::new(Conn::new(to_client)),
    );
    let queue = Arc::new(Queue::new());
    let (started, starts) = mpsc::channel();
    let end = Arc::clone(&client);
    thread::spawn(move || end.serve(&mut Reader::new(BufReader::new(client_in)), |_| ()));
    let (end, requests) = (Arc::clone(&server), Arc::clone(&queue));
    thread::spawn(move || {
        let mut from = Reader::new(BufReader::new(server_in));
        end.serve(&mut from, |request| requests.accept(&end, request).unwrap())
    });
    thread::spawn(move || queue.work(&server, |job| Some(hover(&started, job))));
    let hover = client.begin("textDocument/hover", |out| out.push_str("{}"));
    let hover = hover.unwrap();
    starts.recv_timeout(LIMIT).unwrap();
    let named = format!("{{\"id\":{}}}", hover.id());
    let cancel = client.notify("$/cancelRequest", |out| out.push_str(&named));
    cancel.unwrap();
    match hover.wait_for(LIMIT) {
        Some(Err(CallError::Refused(error))) => {
            assert_eq!((error.code, &*error.message), (0, "cancelled hover"));
        }
        other => panic!("{other:?}"),
    }
}
