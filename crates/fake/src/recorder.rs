//! A server for the tests of the editor: it writes down what the editor
//! sends in the notation of the Go program that recorded upstream's
//! editor, and sends the editor what a test tells it to.

use std::io::{self, BufReader, PipeReader, PipeWriter};
use std::thread;
use std::time::Duration;

use json::{Object, Value};
use jsonrpc::{Call, Frame, Id, Message, Reader, ResponseError};

use crate::tests::scratch;
use crate::{Config, Editor, Entry, Sandbox, Variable};

/// A copy of `value` with the members of every object in the order of
/// their keys.
fn sorted<'a>(value: &Value<'a>) -> Value<'a> {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        Value::Object(object) => {
            let mut members = Object::new();
            for (key, member) in object.iter() {
                members.insert(key.to_owned(), sorted(member));
            }
            members.sort_keys();
            Value::Object(members)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

/// JSON as the Go program writes it down: `null` for nothing, and the
/// keys of every object in order.
fn canonical(text: &[u8]) -> String {
    if text.is_empty() {
        return "null".to_owned();
    }
    json::to_string(&sorted(&json::parse(text).unwrap()))
}

/// A server that writes down what the editor sends, as the one of the Go
/// program does.
struct Recorder {
    reader: Reader<BufReader<PipeReader>>,
    output: PipeWriter,
    frame: Frame,
    /// What to send the editor when it calls or sends `rgopls/ask`: a
    /// call for a method with parameters, or a notification when the
    /// method starts with `tell `.
    script: Vec<[String; 2]>,
    lines: Vec<String>,
}

impl Recorder {
    /// Serves the editor until it sends `exit`, and returns the lines.
    fn serve(mut self) -> Vec<String> {
        loop {
            let body = self.reader.read().unwrap().to_vec();
            let message = jsonrpc::decode(&body).unwrap();
            if matches!(&message, Message::Call(call) if call.method == "rgopls/quit") {
                // The server hangs up without an answer.
                return self.lines;
            }
            let note = match message {
                Message::Call(call) => {
                    self.answer(&call);
                    continue;
                }
                Message::Notification(note) => note,
                Message::Response(_) => panic!("an answer to no question"),
            };
            if note.method == "rgopls/ask" {
                self.run_script();
                continue;
            }
            let params = canonical(note.params);
            self.lines.push(format!("notify {} {params}", note.method));
            if note.method == "exit" {
                // Returning drops the pipe, which hangs up.
                return self.lines;
            }
        }
    }

    fn run_script(&mut self) {
        for step in std::mem::take(&mut self.script) {
            self.ask(&step);
        }
    }

    fn answer(&mut self, call: &Call<'_>) {
        match &*call.method {
            "rgopls/ask" => {
                self.run_script();
                self.frame.result(&call.id, |_| {});
            }
            "rgopls/fail" => {
                let error = ResponseError {
                    code: 7,
                    message: "no".into(),
                    data: &[],
                };
                self.frame.error(&call.id, &error);
            }
            method => {
                let params = canonical(call.params);
                self.lines.push(format!("call {method} {params}"));
                let first = method == "initialize";
                // Upstream counts its calls from 1.
                assert_eq!(call.id == Id::number(1), first, "the id of {method}");
                let result = if first {
                    r#"{"capabilities":{"hoverProvider":true}}"#
                } else {
                    ""
                };
                self.frame.result(&call.id, |out| out.push_str(result));
            }
        }
        self.frame.send(&mut self.output).unwrap();
    }

    /// Sends one step of the script, and for a call writes down the
    /// question and the answer of the editor.
    fn ask(&mut self, [method, params]: &[String; 2]) {
        if let Some(method) = method.strip_prefix("tell ") {
            self.frame.notification(method, |out| out.push_str(params));
            self.frame.send(&mut self.output).unwrap();
            return;
        }
        self.lines
            .push(format!("ask {method} {}", canonical(params.as_bytes())));
        let id = Id::number(100);
        self.frame.call(&id, method, |out| out.push_str(params));
        self.frame.send(&mut self.output).unwrap();
        let body = self.reader.read().unwrap().to_vec();
        let Message::Response(response) = jsonrpc::decode(&body).unwrap() else {
            panic!("the editor did not answer {method}");
        };
        assert_eq!(response.id, id, "the answer is to the question");
        self.lines.push(match response.error {
            Some(error) => format!("error {} {}", error.code, error.message),
            None => format!("answer {}", canonical(response.result)),
        });
    }
}

/// A sandbox, and an editor in it that is connected to a [`Recorder`].
pub struct Session {
    pub sandbox: Sandbox,
    pub editor: Editor,
    pub server: thread::JoinHandle<Vec<String>>,
}

impl Session {
    /// Starts a session for the files of the archive `content`. Its
    /// `settings.json`, `capabilities.json` and `env` configure the
    /// editor as they do in a marker test.
    pub fn start(content: &[u8], script: &[[&str; 2]], timeout: Duration) -> Self {
        let archive = txtar::parse(content);
        let mut files = Vec::new();
        let mut settings = Value::Null;
        let mut capabilities = None;
        let mut env = Vec::new();
        for file in &archive.files {
            match &*file.name {
                "settings.json" => settings = json::parse(&file.data).unwrap(),
                "capabilities.json" => capabilities = Some(&*file.data),
                "env" => env = variables(&file.data),
                name => files.push(Entry {
                    name,
                    data: &file.data,
                }),
            }
        }
        let sandbox = Sandbox::new(&scratch(), &files, &[]).unwrap();
        let config = Config {
            settings: &settings,
            capabilities,
            env: &env,
            timeout,
        };
        let work = protocol::uri_from_path(&sandbox.workdir().to_string_lossy());
        let (from_editor, to_server) = io::pipe().unwrap();
        let (from_server, to_editor) = io::pipe().unwrap();
        let recorder = Recorder {
            reader: Reader::new(BufReader::new(from_editor)),
            output: to_editor,
            frame: Frame::new(),
            script: script
                .iter()
                .map(|step| step.map(|part| part.replace("$WORK", &work)))
                .collect(),
            lines: Vec::new(),
        };
        let server = thread::spawn(move || recorder.serve());
        let editor = Editor::connect(&sandbox, &config, from_server, to_server).unwrap();
        Self {
            sandbox,
            editor,
            server,
        }
    }

    /// Closes the editor, deletes the sandbox and returns what the server
    /// wrote down, with `$ROOT` for the directory of the sandbox.
    pub fn end(self) -> String {
        self.editor.close().unwrap();
        let lines = self.server.join().unwrap();
        let root = self.sandbox.root().to_string_lossy().into_owned();
        self.sandbox.remove().unwrap();
        lines.join("\n").replace(&root, "$ROOT")
    }
}

/// The variables of an `env` file: `NAME=value` fields between spaces.
fn variables(data: &[u8]) -> Vec<Variable> {
    let text = String::from_utf8_lossy(data);
    let fields = text.split_whitespace();
    let pairs = fields.map(|field| field.split_once('=').unwrap_or((field, "")));
    pairs
        .map(|(name, value)| Variable {
            name: name.to_owned(),
            value: value.to_owned(),
        })
        .collect()
}
