//! The server side of the transport, as the Go SDK's `SSEHandler`
//! serves it behind Go's `net/http`: a `GET` starts a session and holds
//! its stream of events, and each message of the client is a `POST` to
//! the path the first event names.

use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher as _, Hasher as _};
use std::io::{self, BufReader, ErrorKind, Read as _, Write as _};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use crate::http::{Head, write_chunk};
use crate::methods;
use crate::session::{Host, Session};
use crate::sse;

/// The sessions by their ids.
type Sessions = Mutex<HashMap<String, Arc<Session>>>;

/// What the threads of a server share.
struct Shared {
    host: Arc<dyn Host>,
    sessions: Sessions,
    /// Whether the server listens on a loopback address, which makes it
    /// refuse requests for another host.
    loopback: bool,
}

/// Serves MCP on `listener` with the tools of `host`, each connection on
/// a thread of its own, until the listener fails.
pub fn serve(listener: &TcpListener, host: Arc<dyn Host>) {
    let loopback = listener
        .local_addr()
        .is_ok_and(|address| address.ip().is_loopback());
    let shared = Arc::new(Shared {
        host,
        sessions: Mutex::new(HashMap::new()),
        loopback,
    });
    for connection in listener.incoming() {
        let (Ok(connection), shared) = (connection, Arc::clone(&shared)) else {
            continue;
        };
        // A client that hangs up in the middle is its own affair.
        thread::spawn(move || drop(exchange(connection, &shared)));
    }
}

/// Answers the requests that come on `connection` until it ends or a
/// request asks to close it.
fn exchange(mut connection: TcpStream, shared: &Shared) -> io::Result<()> {
    let mut input = BufReader::new(connection.try_clone()?);
    loop {
        let head = match Head::read(&mut input) {
            Ok(head) => head,
            Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(()),
            Err(error) => return Err(error),
        };
        let mut body = Vec::new();
        let framed = ["Content-Length", "Transfer-Encoding"];
        if framed.iter().any(|name| head.header(name).is_some()) {
            head.body(&mut input).read_to_end(&mut body)?;
        }
        let closing = head
            .header("Connection")
            .is_some_and(|value| value.eq_ignore_ascii_case("close"));
        let answer = Answer {
            out: &mut connection,
            date: shared.host.date(),
            closing,
        };
        let [method, target] = head.request().unwrap_or_default();
        if method == "GET" && allowed(&head, shared).is_ok() {
            return stream(answer, target, shared);
        }
        request(answer, &head, &body, shared)?;
        if closing {
            return Ok(());
        }
    }
}

/// How to answer one request.
struct Answer<'c> {
    out: &'c mut TcpStream,
    /// The value of the header `Date`.
    date: String,
    /// Whether the client asked to close the connection after it.
    closing: bool,
}

impl Answer<'_> {
    /// Answers with `status` and the text `text`, as Go's `http.Error`
    /// does, with the headers `extra` before those of the error.
    fn error(self, status: u16, text: &str, extra: &str) -> io::Result<()> {
        let body = format!("{text}\n");
        let closing = if self.closing {
            "Connection: close\r\n"
        } else {
            ""
        };
        write!(
            self.out,
            "HTTP/1.1 {status} {}\r\n{extra}Content-Type: text/plain; charset=utf-8\r\n\
             X-Content-Type-Options: nosniff\r\nDate: {}\r\nContent-Length: {}\r\n{closing}\r\n{body}",
            reason(status),
            self.date,
            body.len(),
        )?;
        self.out.flush()
    }

    /// Answers that a posted message was taken in.
    fn accepted(self) -> io::Result<()> {
        let closing = if self.closing {
            "Connection: close\r\n"
        } else {
            ""
        };
        write!(
            self.out,
            "HTTP/1.1 202 Accepted\r\nDate: {}\r\nContent-Length: 0\r\n{closing}\r\n",
            self.date
        )?;
        self.out.flush()
    }
}

/// The words of a status the server answers with.
fn reason(status: u16) -> &'static str {
    const REASONS: [(u16, &str); 7] = [
        (202, "Accepted"),
        (400, "Bad Request"),
        (403, "Forbidden"),
        (404, "Not Found"),
        (405, "Method Not Allowed"),
        (415, "Unsupported Media Type"),
        (500, "Internal Server Error"),
    ];
    let known = REASONS.iter().find(|(code, _)| *code == status);
    known.map_or("Unknown", |(_, reason)| reason)
}

/// Whether a server on a loopback address takes a request for the host
/// that `head` names: one on a loopback address only, against the
/// rebinding of names. The refusal is the text of the error.
fn allowed(head: &Head, shared: &Shared) -> Result<(), String> {
    let host = head.header("Host").unwrap_or_default();
    if !shared.loopback || is_loopback(host) {
        return Ok(());
    }
    Err(format!(
        "Forbidden: invalid Host header {}",
        gosyntax::literal::quote(host)
    ))
}

/// Whether `host`, with or without a port, is `localhost` or a loopback
/// address, as the SDK's `util.IsLoopback` decides.
fn is_loopback(host: &str) -> bool {
    let unported = || {
        if host.matches(':').count() == 1 {
            host.split(':').next().unwrap_or_default()
        } else {
            host
        }
    };
    let name = host.strip_prefix('[').map_or_else(unported, |bracketed| {
        bracketed.split(']').next().unwrap_or_default()
    });
    name.eq_ignore_ascii_case("localhost")
        || name.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Answers a request that does not start a stream: a posted message, or
/// the refusal of what else comes.
fn request(answer: Answer<'_>, head: &Head, body: &[u8], shared: &Shared) -> io::Result<()> {
    if let Err(refused) = allowed(head, shared) {
        return answer.error(403, &refused, "");
    }
    let [method, target] = head.request().unwrap_or_default();
    if method != "POST" {
        return answer.error(405, "Method Not Allowed", "Allow: GET, POST\r\n");
    }
    let media = head.header("Content-Type").unwrap_or_default();
    let media = media.split(';').next().unwrap_or_default().trim();
    if !media.eq_ignore_ascii_case("application/json") {
        return answer.error(415, "Content-Type must be 'application/json'", "");
    }
    let id = session_id(target);
    if id.is_empty() {
        return answer.error(400, "sessionid must be provided", "");
    }
    let session = shared
        .sessions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&id)
        .cloned();
    let Some(session) = session else {
        return answer.error(404, "session not found", "");
    };
    let Ok(message) = jsonrpc::decode(body) else {
        return answer.error(400, "failed to parse body", "");
    };
    if let Err(refused) = methods::check(&message) {
        return answer.error(400, &refused, "");
    }
    answer.accepted()?;
    session.receive(&message);
    Ok(())
}

/// The value of the parameter `sessionid` in the query of `target`.
fn session_id(target: &str) -> String {
    let query = target.split_once('?').map_or("", |(_, query)| query);
    let pair = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("sessionid="));
    pair.unwrap_or_default().to_owned()
}

/// A new session id: 26 letters and digits of base 32 that hold 128
/// random bits, as Go's `rand.Text` makes them.
fn new_id() -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut id = String::with_capacity(26);
    for half in 0..2_u8 {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u8(half);
        let mut bits = hasher.finish();
        for _ in 0..13 {
            let digit = usize::try_from(bits % 32).unwrap_or_default();
            id.push(char::from(ALPHABET.get(digit).copied().unwrap_or(b'A')));
            bits /= 32;
        }
    }
    id
}

/// Answers the `GET` for `target`: starts a session, names the path to
/// post to in the first event, and sends the session's events until the
/// client hangs up.
fn stream(answer: Answer<'_>, target: &str, shared: &Shared) -> io::Result<()> {
    let out = answer.out;
    write!(
        out,
        "HTTP/1.1 200 OK\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\
         Content-Type: text/event-stream\r\nDate: {}\r\nTransfer-Encoding: chunked\r\n\r\n",
        answer.date
    )?;
    let id = new_id();
    let (outbox, events) = mpsc::channel();
    let session = Arc::new(Session::new(Arc::clone(&shared.host), outbox.clone()));
    let sessions = &shared.sessions;
    // The session is there before the client hears where to post.
    sessions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id.clone(), session);
    let path = target.split('?').next().unwrap_or_default();
    let endpoint = format!("{path}?sessionid={id}");
    let mut sent = write_chunk(out, &sse::encode("endpoint", endpoint.as_bytes()));
    let watched = out.try_clone();
    if let (Ok(()), Ok(mut watched)) = (&sent, watched) {
        thread::spawn(move || {
            // The client sends nothing more; its end, or a failure, ends
            // the stream.
            drop(io::copy(&mut watched, &mut io::sink()));
            drop(outbox.send(None));
        });
    } else {
        drop(outbox.send(None));
    }
    while sent.is_ok() {
        let Ok(Some(data)) = events.recv() else {
            break;
        };
        sent = write_chunk(out, &sse::encode("message", &data));
    }
    sessions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&id);
    sent
}
