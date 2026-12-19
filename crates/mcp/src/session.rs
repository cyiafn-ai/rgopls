//! One session of a server: what the Go SDK's `ServerSession` and
//! `Server` answer each message with, given the tools of the program
//! that serves.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};

use gosyntax::literal::quote;
use json::Value;
use jsonrpc::{Id, Message};

use crate::methods::{BEFORE_INITIALIZE, REMOVED, newer_protocol};
use crate::schema;

/// A tool that a server offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tool {
    /// Its name, which calls name it by.
    pub name: &'static str,
    /// What it does, for the model that calls it.
    pub description: &'static str,
    /// The JSON schema of its arguments.
    pub input: &'static str,
    /// The JSON schema of its structured result, if it has one.
    pub output: Option<&'static str>,
}

/// The name and the version a server tells its clients.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Implementation {
    /// The name of the server.
    pub name: &'static str,
    /// Its version.
    pub version: &'static str,
}

/// The code, the text and the JSON data, or nothing, of an error.
pub type Fault = (i64, String, String);

/// What hears how a call of a tool ended: its text, or the text of its
/// failure.
pub type Done = Box<dyn FnOnce(Result<String, String>) + Send>;

/// What the program that serves supplies.
pub trait Host: Send + Sync + 'static {
    /// The name and the version of the server.
    fn implementation(&self) -> Implementation;
    /// The tools of a session that starts now.
    fn tools(&self) -> Vec<Tool>;
    /// Calls `tool` with `arguments`, the JSON text of an object that
    /// fits its schema, and hands how it ends to `done`, at once or later
    /// from another thread.
    fn call(&self, tool: &'static str, arguments: &[u8], done: Done);
    /// The date of an answer sent now, as the header `Date` has it.
    fn date(&self) -> String;
}

/// What a session sends on its stream of events: a message, or nothing
/// to end the stream.
pub type Outbox = Sender<Option<Vec<u8>>>;

/// The protocols a session can initialize in, newest first.
pub const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// The capabilities of every session.
const CAPABILITIES: &str = r#"{"logging":{},"tools":{"listChanged":true}}"#;

/// The members that the SDK puts before what a list holds.
const LISTED: &str = r#"{"ttlMs":0,"cacheScope":"public","#;

/// The code of the SDK's errors that have no code of their own.
pub const UNCODED: i64 = 0;
/// The code of an unknown method.
pub const NOT_FOUND: i64 = -32_601;
/// The code of parameters that do not fit.
pub const INVALID_PARAMS: i64 = -32_602;

/// A session: the tools it offers, whether it is initialized, and where
/// its events go.
pub struct Session {
    host: Arc<dyn Host>,
    tools: Vec<Tool>,
    initialized: Mutex<bool>,
    outbox: Outbox,
}

impl Session {
    /// A session that offers the tools `host` has now and sends its
    /// events to `outbox`.
    pub fn new(host: Arc<dyn Host>, outbox: Outbox) -> Self {
        let mut tools = host.tools();
        tools.sort_by_key(|tool| tool.name);
        Self {
            host,
            tools,
            initialized: Mutex::new(false),
            outbox,
        }
    }

    /// Takes in `message`, which [`methods::check`](crate::methods::check) let through. A call is
    /// answered on the stream of events; nothing else is.
    pub fn receive(&self, message: &Message<'_>) {
        let Message::Call(call) = message else {
            return;
        };
        let (method, params) = (&*call.method, call.params);
        let parsed = json::parse(params).unwrap_or_default();
        let newer = match newer_protocol(&parsed) {
            Ok(newer) => newer,
            Err((code, text, data)) => return self.send(&error(&call.id, code, &text, &data)),
        };
        let mut initialized = self
            .initialized
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if newer && REMOVED.contains(&method) {
            let text = format!("{} is not supported in the new protocol", quote(method));
            return self.send(&error(&call.id, NOT_FOUND, &text, ""));
        }
        if !BEFORE_INITIALIZE.contains(&method) {
            if newer {
                *initialized = true;
            } else if !*initialized {
                let text = format!(
                    "method {} is invalid during session initialization",
                    quote(method)
                );
                return self.send(&error(&call.id, UNCODED, &text, ""));
            }
        }
        if method == "server/discover" && !newer {
            let text = "method not found: \"server/discover\"";
            return self.send(&error(&call.id, NOT_FOUND, text, ""));
        }
        let answer = match method {
            "initialize" if *initialized => Err((
                UNCODED,
                "duplicate \"initialize\" received".to_owned(),
                String::new(),
            )),
            "initialize" => {
                *initialized = true;
                Ok(self.initialize(&parsed))
            }
            "tools/call" => {
                drop(initialized);
                return self.call(&call.id, &parsed, params);
            }
            _ => self.answer(method, &parsed),
        };
        let message = match answer {
            Ok(result) => success(&call.id, &result),
            Err((code, text, data)) => error(&call.id, code, &text, &data),
        };
        self.send(&message);
    }

    /// Sends `message` on the stream of events.
    fn send(&self, message: &str) {
        // The stream may have ended, and then nobody hears the answer.
        drop(self.outbox.send(Some(message.as_bytes().to_vec())));
    }

    /// The result of `initialize` with the parameters `params`: the
    /// protocol the client asks for if the server speaks it, else the
    /// newest.
    fn initialize(&self, params: &Value<'_>) -> String {
        let asked = params.get("protocolVersion").and_then(Value::as_str);
        let version = asked
            .and_then(|asked| VERSIONS.iter().find(|known| **known == asked))
            .unwrap_or(&VERSIONS[0]);
        let mut out = format!("{{\"capabilities\":{CAPABILITIES},\"protocolVersion\":");
        json::write_str(&mut out, version);
        out.push_str(",\"serverInfo\":");
        self.write_info(&mut out);
        out.push('}');
        out
    }

    /// Appends the name and the version of the server as an object.
    fn write_info(&self, out: &mut String) {
        let info = self.host.implementation();
        out.push_str("{\"name\":");
        json::write_str(out, info.name);
        out.push_str(",\"version\":");
        json::write_str(out, info.version);
        out.push('}');
    }

    /// The answer to a call of `method` other than `initialize` and
    /// `tools/call`: its result, or the code, text and data of its error.
    fn answer(&self, method: &str, params: &Value<'_>) -> Result<String, Fault> {
        let invalid = |text: String| Err((INVALID_PARAMS, text, String::new()));
        match method {
            "server/discover" => Ok(self.discover()),
            "ping" | "logging/setLevel" => Ok("{}".to_owned()),
            "tools/list" => Ok(self.listed()),
            "prompts/list" => Ok(format!("{LISTED}\"prompts\":[]}}")),
            "resources/list" => Ok(format!("{LISTED}\"resources\":[]}}")),
            "resources/templates/list" => Ok(format!("{LISTED}\"resourceTemplates\":[]}}")),
            "prompts/get" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                invalid(format!("unknown prompt {}", quote(name)))
            }
            "resources/read" => {
                let uri = params
                    .get("uri")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let mut data = "{\"uri\":".to_owned();
                json::write_str(&mut data, uri);
                data.push('}');
                Err((INVALID_PARAMS, "Resource not found".to_owned(), data))
            }
            "subscriptions/listen" => {
                invalid("invalid params: missing required 'notifications' field".to_owned())
            }
            _ => Err((
                NOT_FOUND,
                format!("method not found: {}", quote(method)),
                String::new(),
            )),
        }
    }

    /// The answer to `server/discover`: what the server offers.
    fn discover(&self) -> String {
        let mut out =
            r#"{"resultType":"complete","_meta":{"io.modelcontextprotocol/serverInfo":"#.to_owned();
        self.write_info(&mut out);
        out.push_str(r#"},"ttlMs":0,"cacheScope":"public","supportedVersions":["#);
        for (at, version) in VERSIONS.iter().enumerate() {
            if at > 0 {
                out.push(',');
            }
            json::write_str(&mut out, version);
        }
        out.push_str("],\"capabilities\":");
        out.push_str(CAPABILITIES);
        out.push('}');
        out
    }

    /// The result of `tools/list`: every tool, by name.
    fn listed(&self) -> String {
        let mut out = format!("{LISTED}\"tools\":[");
        for (at, tool) in self.tools.iter().enumerate() {
            if at > 0 {
                out.push(',');
            }
            out.push_str("{\"description\":");
            json::write_str(&mut out, tool.description);
            out.push_str(",\"inputSchema\":");
            out.push_str(tool.input);
            out.push_str(",\"name\":");
            json::write_str(&mut out, tool.name);
            if let Some(output) = tool.output {
                out.push_str(",\"outputSchema\":");
                out.push_str(output);
            }
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    /// Answers the call `id` of `tools/call` with the parameters
    /// `params`, whose text is `raw`: an error for a tool the session
    /// does not offer, a failed result for arguments that do not fit
    /// its schema, and otherwise the result of the host, once it comes.
    fn call(&self, id: &Id<'_>, params: &Value<'_>, raw: &[u8]) {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some(tool) = self.tools.iter().find(|tool| tool.name == name) else {
            let text = format!("unknown tool {}", quote(name));
            return self.send(&error(id, INVALID_PARAMS, &text, ""));
        };
        let arguments = arguments_of(raw);
        let schema = json::parse(tool.input.as_bytes()).unwrap_or_default();
        if let Err(failure) = schema::check(arguments, &schema) {
            let failure = format!("validating \"arguments\": {failure}");
            return self.send(&success(id, &tool_result(&Err(failure))));
        }
        let (id, outbox) = (id.clone().into_owned(), self.outbox.clone());
        let done: Done = Box::new(move |outcome| {
            let message = success(&id, &tool_result(&outcome));
            drop(outbox.send(Some(message.into_bytes())));
        });
        self.host.call(tool.name, arguments, done);
    }
}

/// The JSON text of the member `arguments` of the parameters `raw`, or
/// nothing when there is none.
fn arguments_of(raw: &[u8]) -> &[u8] {
    let mut found: &[u8] = &[];
    let scanned = json::members(raw, |key, value| {
        if key == "arguments" {
            found = value;
        }
    });
    if scanned.is_err() || found == b"null" {
        &[]
    } else {
        found
    }
}

/// The result of a call of a tool that ended with `outcome`: its text,
/// marked as an error if it failed.
fn tool_result(outcome: &Result<String, String>) -> String {
    let (text, failed) = match outcome {
        Ok(text) => (text, false),
        Err(text) => (text, true),
    };
    let mut out = "{\"content\":[{\"type\":\"text\",\"text\":".to_owned();
    json::write_str(&mut out, text);
    out.push_str("}]");
    if failed {
        out.push_str(",\"isError\":true");
    }
    out.push('}');
    out
}

/// The answer to the call `id` with `result`, as the SDK writes it.
fn success(id: &Id<'_>, result: &str) -> String {
    let mut out = "{\"jsonrpc\":\"2.0\",\"id\":".to_owned();
    id.write(&mut out);
    out.push_str(",\"result\":");
    out.push_str(result);
    out.push('}');
    out
}

/// The answer to the call `id` with an error of `code`, `text` and the
/// JSON `data`, if that is not empty.
fn error(id: &Id<'_>, code: i64, text: &str, data: &str) -> String {
    let mut out = "{\"jsonrpc\":\"2.0\",\"id\":".to_owned();
    id.write(&mut out);
    out.push_str(",\"error\":{\"code\":");
    json::write_int(&mut out, code);
    out.push_str(",\"message\":");
    json::write_str(&mut out, text);
    if !data.is_empty() {
        out.push_str(",\"data\":");
        out.push_str(data);
    }
    out.push_str("}}");
    out
}
