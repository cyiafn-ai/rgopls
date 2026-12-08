//! A server for tests: it speaks the transport as the Go SDK's
//! `SSEHandler` does, hands each message a client posts to the test, and
//! sends the events the test tells it to.

use std::io::{self, BufReader, ErrorKind, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use crate::http::{Head, write_chunk};
use crate::sse;

/// The path a client is told to post to.
const ENDPOINT: &str = "/?sessionid=stub";

/// What the stub does besides sending events. The default is what the
/// SDK's server does.
#[derive(Clone, Debug, Default)]
pub struct Script {
    /// The status of the answer to the request for events, or zero for
    /// success.
    pub get: u16,
    /// The name of the first event, or empty for `endpoint`.
    pub first: String,
    /// Whether the stream of events ends before its first event.
    pub silent: bool,
    /// The status of the answer to each posted message in order. Zero,
    /// like no status, is `202 Accepted`.
    pub posts: Vec<u16>,
}

/// The data of each event to send, and nothing to end the stream.
type Outbox = Receiver<Option<Vec<u8>>>;

/// What the threads of a stub share.
#[derive(Debug)]
struct Shared {
    script: Script,
    /// How many messages have been posted.
    posts: AtomicUsize,
    posted: Sender<Vec<u8>>,
    events: Mutex<Outbox>,
    stopped: AtomicBool,
}

/// A server that runs until it is dropped.
#[derive(Debug)]
pub struct Stub {
    address: String,
    posted: Receiver<Vec<u8>>,
    events: Sender<Option<Vec<u8>>>,
    shared: Arc<Shared>,
}

/// The words of a status the stub answers with.
fn reason(status: u16) -> &'static str {
    const REASONS: [(u16, &str); 6] = [
        (200, "OK"),
        (202, "Accepted"),
        (400, "Bad Request"),
        (404, "Not Found"),
        (415, "Unsupported Media Type"),
        (500, "Internal Server Error"),
    ];
    let known = REASONS.iter().find(|(code, _)| *code == status);
    known.map_or("Unknown", |(_, reason)| reason)
}

/// Answers with `status` and no body.
fn answer(output: &mut TcpStream, status: u16) -> io::Result<()> {
    let reason = reason(status);
    write!(
        output,
        "HTTP/1.1 {status} {reason}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
}

/// Answers the request for events: sends what the test tells the stub to
/// send until the test ends the stream or drops the stub.
fn stream(output: &mut TcpStream, shared: &Shared) -> io::Result<()> {
    let script = &shared.script;
    if script.get != 0 {
        return answer(output, script.get);
    }
    output.write_all(
        b"HTTP/1.1 200 OK\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\
          Content-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n",
    )?;
    if !script.silent {
        let first = if script.first.is_empty() {
            "endpoint"
        } else {
            &script.first
        };
        write_chunk(output, &sse::encode(first, ENDPOINT.as_bytes()))?;
        let events = shared.events.lock().unwrap_or_else(PoisonError::into_inner);
        while let Ok(Some(data)) = events.recv() {
            write_chunk(output, &sse::encode("message", &data))?;
        }
    }
    write_chunk(output, b"")
}

/// Reads one request and answers it.
fn exchange(mut output: TcpStream, shared: &Shared) -> io::Result<()> {
    let mut input = BufReader::new(output.try_clone()?);
    let head = Head::read(&mut input)?;
    let [method, target] = head
        .request()
        .ok_or_else(|| io::Error::from(ErrorKind::InvalidData))?;
    if method == "GET" {
        return stream(&mut output, shared);
    }
    let mut body = vec![0; head.content_length()];
    input.read_exact(&mut body)?;
    if head.header("Content-Type") != Some("application/json") {
        return answer(&mut output, 415);
    }
    if target != ENDPOINT {
        return answer(&mut output, 404);
    }
    let index = shared.posts.fetch_add(1, Ordering::SeqCst);
    let status = shared.script.posts.get(index).copied().unwrap_or(0);
    // The test may be gone already, and then nobody wants the message.
    drop(shared.posted.send(body));
    answer(&mut output, if status == 0 { 202 } else { status })
}

/// Takes connections in, each on a thread of its own, until the stub is
/// dropped.
fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    for connection in listener.incoming() {
        if shared.stopped.load(Ordering::SeqCst) {
            break;
        }
        let (Ok(connection), shared) = (connection, Arc::clone(shared)) else {
            continue;
        };
        // A client that hangs up in the middle is its own affair.
        thread::spawn(move || drop(exchange(connection, &shared)));
    }
}

impl Stub {
    /// Starts a server on a free port of this machine.
    ///
    /// # Errors
    ///
    /// When no port can be listened on.
    pub fn start(script: Script) -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?.to_string();
        let (posted_sender, posted) = mpsc::channel();
        let (events, events_receiver) = mpsc::channel();
        let shared = Arc::new(Shared {
            script,
            posts: AtomicUsize::new(0),
            posted: posted_sender,
            events: Mutex::new(events_receiver),
            stopped: AtomicBool::new(false),
        });
        let serving = Arc::clone(&shared);
        thread::spawn(move || accept(&listener, &serving));
        Ok(Self {
            address,
            posted,
            events,
            shared,
        })
    }

    /// The host and port the server listens on.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The next message a client posted, if one comes within `wait`.
    #[must_use]
    pub fn posted(&self, wait: Duration) -> Option<Vec<u8>> {
        self.posted.recv_timeout(wait).ok()
    }

    /// Sends `message` to the client as an event.
    pub fn send(&self, message: &[u8]) {
        // Without a client there is nobody to send to.
        drop(self.events.send(Some(message.to_vec())));
    }

    /// Ends the stream of events.
    pub fn hang_up(&self) {
        drop(self.events.send(None));
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::SeqCst);
        // Wakes the thread that waits for the next connection.
        drop(TcpStream::connect(&self.address));
    }
}
