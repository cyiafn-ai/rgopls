//! The client: the Go SDK's `Client.Connect` over its
//! `SSEClientTransport`, and `ClientSession.CallTool`.

use std::io::{self, BufReader, Write as _};
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use gosyntax::literal::quote;
use json::Value;
use jsonrpc::{Call, Frame, Id, Message, ResponseError};

use crate::content::{self, Content};
use crate::fault::{SessionError, calling, failure};
use crate::http::Head;
use crate::sse;

/// The protocol the SDK asks for first, which no server over this
/// transport speaks, and the one it falls back to.
const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-11-25";

/// The versions of the protocol an answer to `initialize` may name.
const SUPPORTED: [&str; 5] = [MODERN, LEGACY, "2025-06-18", "2025-03-26", "2024-11-05"];

/// The codes of the SDK's errors for what this client refuses.
const UNSUPPORTED_METHOD: i64 = -31001;
const INVALID_PARAMS: i64 = -32602;

/// Who connects, and how long it waits for the server.
#[derive(Clone, Copy, Debug)]
pub struct Client<'a> {
    /// The name the client gives the server.
    pub name: &'a str,
    /// The version the client gives the server.
    pub version: &'a str,
    /// How long a step waits for the server before it fails.
    pub timeout: Duration,
}

/// A call that is sent and not answered yet.
#[derive(Clone, Copy, Debug)]
pub struct Pending {
    id: i64,
    method: &'static str,
    deadline: Instant,
}

/// A session with a server, ready for calls.
#[derive(Debug)]
pub struct Session {
    /// The host and port of the server.
    address: String,
    /// The path that messages are posted to.
    endpoint: String,
    /// The data of each event. The other end is gone once the stream
    /// has ended.
    events: Receiver<Vec<u8>>,
    frame: Frame,
    /// The id of the last call made.
    last_id: i64,
    /// Why the session is over, once a write or the stream has failed.
    closing: Option<String>,
    timeout: Duration,
}

/// Hands the data of each event of `stream` to `events`, up to the
/// end of the stream.
fn pump<R: io::BufRead>(mut stream: R, events: &Sender<Vec<u8>>) {
    while let Ok(Some(event)) = sse::read_event(&mut stream) {
        // Once the session is gone nobody takes the events. The stream
        // is still read to its end, which comes when the server goes.
        drop(events.send(event.data));
    }
}

impl Client<'_> {
    /// Asks the server at `address`, a host and port, for its events.
    /// The session it returns has not said hello yet.
    fn open(&self, address: &str) -> Result<Session, SessionError> {
        let stream = TcpStream::connect(address);
        let mut stream = stream.map_err(|error| failure(format!("connecting: {error}")))?;
        let asked = stream
            .set_read_timeout(Some(self.timeout))
            .and_then(|()| {
                write!(
                    stream,
                    "GET / HTTP/1.1\r\nHost: {address}\r\nAccept: text/event-stream\r\n\r\n"
                )
            })
            .and_then(|()| stream.try_clone());
        let mut input = BufReader::new(asked.map_err(|error| failure(error.to_string()))?);
        let head = Head::read(&mut input).map_err(|error| failure(error.to_string()))?;
        if !head.succeeded() {
            return Err(failure(format!("failed to connect: {}", head.reason())));
        }
        let mut body = BufReader::new(head.body(input));
        let first = sse::read_event(&mut body).map_err(|error| failure(error.to_string()))?;
        let first = first.unwrap_or_default();
        if first.name != "endpoint" {
            let name = quote(&first.name);
            return Err(failure(format!(
                "missing endpoint: first event is {name}, want \"endpoint\""
            )));
        }
        let endpoint = String::from_utf8_lossy(&first.data).into_owned();
        // The events have no deadline: the calls that wait for them do.
        drop(stream.set_read_timeout(None));
        let (sender, events) = mpsc::channel();
        thread::spawn(move || pump(body, &sender));
        Ok(Session {
            address: address.to_owned(),
            endpoint,
            events,
            frame: Frame::new(),
            last_id: 0,
            closing: None,
            timeout: self.timeout,
        })
    }

    /// Connects to the server at `address`, a host and port, and says
    /// hello as the Go SDK's client does: it asks what the server can do
    /// in the protocol of 2026, which no server over this transport
    /// speaks, and then initializes the session in the one before.
    ///
    /// # Errors
    ///
    /// When the server cannot be reached or refuses a step.
    pub fn connect(&self, address: &str) -> Result<Session, SessionError> {
        let mut session = self.open(address)?;
        let name = json::to_string(&Value::from(self.name));
        let version = json::to_string(&Value::from(self.version));
        let info = format!(r#"{{"name":{name},"version":{version}}}"#);
        let roots = r#"{"roots":{"listChanged":true}}"#;
        let discover = format!(
            r#"{{"_meta":{{"io.modelcontextprotocol/clientCapabilities":{roots},"io.modelcontextprotocol/clientInfo":{info},"io.modelcontextprotocol/protocolVersion":"{MODERN}"}}}}"#
        );
        if let Ok(offer) = session.call("server/discover", &discover) {
            let versions = offer.get("supportedVersions").and_then(Value::as_array);
            let modern = |version: &Value<'_>| version.as_str() == Some(MODERN);
            if versions.is_some_and(|versions| versions.iter().any(modern)) {
                return Err(failure(format!(
                    "the server speaks the protocol of {MODERN}, which this client does not"
                )));
            }
        }
        let initialize = format!(
            r#"{{"clientInfo":{info},"protocolVersion":"{LEGACY}","capabilities":{roots}}}"#
        );
        let answer = session.call("initialize", &initialize)?;
        let answered = answer.get("protocolVersion").and_then(Value::as_str);
        let answered = answered.unwrap_or_default();
        if !SUPPORTED.contains(&answered) {
            let answered = quote(answered);
            return Err(failure(format!("unsupported protocol version: {answered}")));
        }
        session
            .frame
            .notification("notifications/initialized", |out| out.push_str("{}"));
        session.post().map_err(failure)?;
        Ok(session)
    }
}

impl Session {
    /// Posts the message in the frame. An error is why the session is
    /// over from now on.
    fn post(&mut self) -> Result<(), String> {
        let sent = self.try_post().map_err(|error| error.to_string());
        let sent = sent.and_then(|head| {
            if head.succeeded() {
                return Ok(());
            }
            Err(format!("failed to write: {}", head.status()))
        });
        if let Err(why) = &sent {
            self.closing = Some(why.clone());
        }
        sent
    }

    /// Posts the message in the frame on a connection of its own, and
    /// reads the head of the answer.
    fn try_post(&self) -> io::Result<Head> {
        let mut stream = TcpStream::connect(&self.address)?;
        stream.set_read_timeout(Some(self.timeout))?;
        let body = self.frame.body();
        let (endpoint, address, length) = (&self.endpoint, &self.address, body.len());
        write!(
            stream,
            "POST {endpoint} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
             Content-Length: {length}\r\n\r\n"
        )?;
        stream.write_all(body)?;
        Head::read(&mut BufReader::new(stream))
    }

    /// Sends the call of `method` with `params`, which is JSON text.
    fn begin(&mut self, method: &'static str, params: &str) -> Result<Pending, SessionError> {
        if let Some(why) = &self.closing {
            let why = format!("connection closed: calling \"{method}\": client is closing: {why}");
            return Err(failure(why));
        }
        self.last_id += 1;
        let id = Id::number(self.last_id);
        self.frame.call(&id, method, |out| out.push_str(params));
        self.post().map_err(|why| calling(method, why))?;
        Ok(Pending {
            id: self.last_id,
            method,
            deadline: Instant::now() + self.timeout,
        })
    }

    /// Takes in the next message of the server, if one comes within
    /// `wait`. The result is the answer to `pending`, when the message
    /// is that.
    fn answer(
        &mut self,
        pending: &Pending,
        wait: Duration,
    ) -> Result<Option<Value<'static>>, SessionError> {
        let method = pending.method;
        let left = pending.deadline.saturating_duration_since(Instant::now());
        let data = match self.events.recv_timeout(wait.min(left)) {
            Ok(data) => data,
            Err(RecvTimeoutError::Disconnected) => {
                self.closing = Some("EOF".to_owned());
                return Err(calling(method, "EOF"));
            }
            Err(RecvTimeoutError::Timeout) if left <= wait => {
                let limit = self.timeout.as_secs();
                return Err(calling(method, format!("no answer within {limit} seconds")));
            }
            Err(RecvTimeoutError::Timeout) => return Ok(None),
        };
        let message = jsonrpc::decode(&data).map_err(|error| {
            self.closing = Some(error.to_string());
            calling(method, &error)
        });
        match message? {
            Message::Response(answer) if answer.id.as_number() == Some(pending.id) => {
                if let Some(error) = answer.error {
                    return Err(calling(method, error.message));
                }
                if answer.result.is_empty() {
                    return Ok(Some(Value::Null));
                }
                let result = json::parse(answer.result).map_err(|error| calling(method, error));
                result.map(|result| Some(result.into_owned()))
            }
            // An answer to another call, and what the server only tells.
            Message::Response(_) | Message::Notification(_) => Ok(None),
            Message::Call(asked) => {
                self.reply(&asked);
                Ok(None)
            }
        }
    }

    /// Answers what the server asks, as the SDK's client does when it
    /// is set up as upstream's tests set it up.
    fn reply(&mut self, asked: &Call<'_>) {
        let refusal = |code, message: String| Err(ResponseError::new(code, message));
        let answer = match &*asked.method {
            "ping" => Ok("{}"),
            "roots/list" => Ok(r#"{"roots":[]}"#),
            "sampling/createMessage" => refusal(
                UNSUPPORTED_METHOD,
                "client does not support CreateMessage".to_owned(),
            ),
            "elicitation/create" => refusal(
                INVALID_PARAMS,
                "client does not support elicitation".to_owned(),
            ),
            method => refusal(
                ResponseError::METHOD_NOT_FOUND,
                format!("method not found: {}", quote(method)),
            ),
        };
        match answer {
            Ok(result) => self.frame.result(&asked.id, |out| out.push_str(result)),
            Err(error) => self.frame.error(&asked.id, &error),
        }
        // A failed write ends the session, which the next call reports.
        drop(self.post());
    }

    /// Calls `method` with `params`, which is JSON text, and waits for
    /// the answer.
    fn call(&mut self, method: &'static str, params: &str) -> Result<Value<'static>, SessionError> {
        let pending = self.begin(method, params)?;
        loop {
            if let Some(result) = self.answer(&pending, Duration::MAX)? {
                return Ok(result);
            }
        }
    }

    /// Sends the call of the tool `name` with `arguments`, a JSON
    /// object as text.
    ///
    /// # Errors
    ///
    /// When the session is over or the server refuses the message.
    pub fn begin_tool(&mut self, name: &str, arguments: &str) -> Result<Pending, SessionError> {
        let name = json::to_string(&Value::from(name));
        let params = format!(r#"{{"name":{name},"arguments":{arguments}}}"#);
        self.begin("tools/call", &params)
    }

    /// Takes in the next message of the server, if one comes within
    /// `wait`, and returns what the tool answered when the message is
    /// the answer to `pending`.
    ///
    /// # Errors
    ///
    /// When the tool or the server fails, the stream of events ends, or
    /// the time of the call runs out.
    pub fn poll_tool(
        &mut self,
        pending: &Pending,
        wait: Duration,
    ) -> Result<Option<Vec<Content>>, SessionError> {
        let Some(result) = self.answer(pending, wait)? else {
            return Ok(None);
        };
        let contents = content::contents(&result);
        contents
            .map(Some)
            .map_err(|error| calling(pending.method, error))
    }

    /// Calls the tool `name` with `arguments`, a JSON object as text,
    /// and waits for what it answers.
    ///
    /// # Errors
    ///
    /// As [`Session::begin_tool`] and [`Session::poll_tool`].
    pub fn call_tool(&mut self, name: &str, arguments: &str) -> Result<Vec<Content>, SessionError> {
        let pending = self.begin_tool(name, arguments)?;
        loop {
            if let Some(contents) = self.poll_tool(&pending, Duration::MAX)? {
                return Ok(contents);
            }
        }
    }
}
