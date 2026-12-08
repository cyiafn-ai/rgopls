//! The test editor: upstream's `fake.Editor` and `fake.Client`, for what
//! the marker tests do with them.

use std::fmt;
use std::fs;
use std::io::{BufReader, ErrorKind, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStderr, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use json::Value;
use jsonrpc::{Call, Frame, Id, Message, ReadError, Reader, ResponseError};

use crate::config::{self, Config};
use crate::fault::EditorError;
use crate::sandbox::Sandbox;
use crate::state::State;

/// A file the editor has open.
#[derive(Debug)]
struct Buffer {
    /// The path below the working directory.
    path: String,
    content: Vec<u8>,
}

/// What a read of the server's output gave: the body of a message.
type Incoming = Result<Vec<u8>, ReadError>;

/// What the server answered a call with.
type Answer = Result<Value<'static>, EditorError>;

/// An editor connected to a language server.
///
/// It runs on the thread that calls it: a message of the server is taken
/// in while the editor waits for an answer or for a condition, and at no
/// other time.
pub struct Editor {
    output: Box<dyn Write + Send>,
    incoming: Receiver<Incoming>,
    frame: Frame,
    /// The id of the last call made.
    last_id: i64,
    workdir: PathBuf,
    /// The settings as JSON text, for when the server asks for them.
    settings: String,
    /// What the server said it can do when it was initialized.
    capabilities: Value<'static>,
    /// Whether the editor said that it resolves the edit of a code action.
    resolves_edits: bool,
    buffers: Vec<Buffer>,
    state: State,
    /// The document changes of every `workspace/applyEdit` the server
    /// sent, which the editor collects and does not make.
    edits: Vec<Value<'static>>,
    timeout: Duration,
    /// The server, when the editor started it.
    server: Option<Process>,
}

/// A server that runs as a process, which ends with the editor.
#[derive(Debug)]
struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        // A server that has ended already cannot be killed, and need not.
        if self.0.kill().is_ok() {
            drop(self.0.wait());
        }
    }
}

impl fmt::Debug for Editor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Editor");
        shown
            .field("workdir", &self.workdir)
            .field("last_id", &self.last_id);
        shown
            .field("buffers", &self.buffers)
            .field("state", &self.state);
        shown.finish_non_exhaustive()
    }
}

/// The language of a file whose name ends with the first of each pair.
const LANGUAGES: [[&str; 2]; 3] = [[".go", "go"], ["tmpl", "gotmpl"], [".s", "go.s"]];

/// The language of the file at `path`, as an editor tells the server.
fn language_id(path: &str) -> &'static str {
    let base = path.rsplit('/').next().unwrap_or(path);
    match base {
        "go.mod" => "go.mod",
        "go.sum" | "go.work.sum" => "go.sum",
        "go.work" => "go.work",
        _ => {
            let known = LANGUAGES.iter().find(|[ending, _]| base.ends_with(ending));
            known.map_or("", |[_, language]| language)
        }
    }
}

/// Reads the messages of the server from `input` and hands them to the
/// editor, until the server hangs up or the editor is gone.
fn pump<R: Read>(input: R, sender: &Sender<Incoming>) {
    let mut reader = Reader::new(BufReader::new(input));
    loop {
        let read = reader.read().map(<[u8]>::to_vec);
        let ended = read.is_err();
        if sender.send(read).is_err() || ended {
            break;
        }
    }
}

/// Parses the parameters or the result of a message, which are empty for
/// `null`.
fn parsed(text: &[u8]) -> Result<Value<'_>, EditorError> {
    if text.is_empty() {
        return Ok(Value::Null);
    }
    json::parse(text).map_err(EditorError::Json)
}

impl Editor {
    /// Connects an editor to the server that reads `output` and writes
    /// `input`, and initializes the server for the working directory of
    /// `sandbox`.
    ///
    /// # Errors
    ///
    /// When the configuration is unsound or the server does not answer.
    pub fn connect<R, W>(
        sandbox: &Sandbox,
        config: &Config<'_>,
        input: R,
        output: W,
    ) -> Result<Self, EditorError>
    where
        R: Read + Send + 'static,
        W: Write + Send + 'static,
    {
        let settings = config::settings(sandbox, config)?;
        let capabilities = config::capabilities(config.capabilities)?;
        let resolves_edits = config::resolves_edits(&capabilities);
        let (sender, incoming) = mpsc::channel();
        thread::spawn(move || pump(input, &sender));
        let mut editor = Self {
            output: Box::new(output),
            incoming,
            frame: Frame::new(),
            last_id: 0,
            workdir: sandbox.workdir().to_path_buf(),
            settings: json::to_string(&settings),
            capabilities: Value::Null,
            resolves_edits,
            buffers: Vec::new(),
            state: State::default(),
            edits: Vec::new(),
            timeout: config.timeout,
            server: None,
        };
        let root = editor.uri("");
        let folder = Value::from([("uri", root.clone().into()), ("name", "work".into())]);
        let info = Value::from([("name", "fake.Editor".into()), ("version", "v1.0.0".into())]);
        let params = Value::from([
            ("processId", 0.into()),
            ("clientInfo", info),
            ("rootUri", root.into()),
            ("capabilities", capabilities),
            ("initializationOptions", settings),
            ("trace", "messages".into()),
            ("workspaceFolders", vec![folder].into()),
        ]);
        let mut result = editor.call("initialize", &params)?;
        let capabilities = result
            .as_object_mut()
            .and_then(|result| result.remove("capabilities"));
        editor.capabilities = capabilities.unwrap_or_default();
        editor.notify("initialized", &Value::from([]))?;
        Ok(editor)
    }

    /// Starts the server `command` and connects an editor to its standard
    /// input and output. The server ends with the editor.
    ///
    /// # Errors
    ///
    /// When the server does not start, and as [`Editor::connect`].
    pub fn launch(
        sandbox: &Sandbox,
        config: &Config<'_>,
        command: &mut Command,
    ) -> Result<Self, EditorError> {
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut server = Process(command.spawn().map_err(EditorError::Start)?);
        let pipes = server.0.stdout.take().zip(server.0.stdin.take());
        let (input, output) =
            pipes.ok_or_else(|| EditorError::Start(ErrorKind::BrokenPipe.into()))?;
        let mut editor = Self::connect(sandbox, config, input, output)?;
        editor.server = Some(server);
        Ok(editor)
    }

    /// What the server writes to its standard error, when the editor
    /// started it with a command that pipes that. Only the first call
    /// gets it.
    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.server.as_mut()?.0.stderr.take()
    }

    /// What the server said it can do.
    #[must_use]
    pub const fn server_capabilities(&self) -> &Value<'static> {
        &self.capabilities
    }

    /// Whether the editor told the server that it asks for the edit of a
    /// code action when the action comes without one: upstream's
    /// `EditResolveSupport`.
    #[must_use]
    pub const fn resolves_edits(&self) -> bool {
        self.resolves_edits
    }

    /// What the server has sent so far.
    #[must_use]
    pub const fn state(&self) -> &State {
        &self.state
    }

    /// The URI of the file at `path` below the working directory.
    #[must_use]
    pub fn uri(&self, path: &str) -> String {
        protocol::uri_from_path(&self.workdir.join(path).to_string_lossy())
    }

    /// Opens the file at `path` below the working directory, with the
    /// content it has on disk. Opening a file again does nothing.
    ///
    /// # Errors
    ///
    /// When the file cannot be read or the server cannot be told.
    pub fn open_file(&mut self, path: &str) -> Result<(), EditorError> {
        if self.buffer(path).is_some() {
            return Ok(());
        }
        let content = fs::read(self.workdir.join(path)).map_err(EditorError::File)?;
        let document = Value::from([
            ("uri", self.uri(path).into()),
            ("languageId", language_id(path).into()),
            ("version", 1.into()),
            ("text", gounicode::lossy(&content).into_owned().into()),
        ]);
        self.buffers.push(Buffer {
            path: path.to_owned(),
            content,
        });
        self.notify(
            "textDocument/didOpen",
            &Value::from([("textDocument", document)]),
        )
    }

    /// The content of the open file at `path`.
    #[must_use]
    pub fn buffer(&self, path: &str) -> Option<&[u8]> {
        let buffer = self.buffers.iter().find(|buffer| buffer.path == path);
        buffer.map(|buffer| buffer.content.as_slice())
    }

    /// How many files are open, which is how many `didOpen` notifications
    /// the server has been sent.
    #[must_use]
    pub const fn opened(&self) -> usize {
        self.buffers.len()
    }

    /// The document changes of every `workspace/applyEdit` the server has
    /// sent since the last time this was asked.
    pub fn take_edits(&mut self) -> Vec<Value<'static>> {
        std::mem::take(&mut self.edits)
    }

    /// Calls `method` with `params` and waits for the answer.
    ///
    /// # Errors
    ///
    /// [`EditorError::Call`] when the server answers with an error, and
    /// otherwise why no answer came.
    pub fn call(&mut self, method: &str, params: &Value<'_>) -> Answer {
        self.last_id += 1;
        let id = Id::number(self.last_id);
        self.frame.call(&id, method, |out| json::write(out, params));
        self.send()?;
        let deadline = Instant::now() + self.timeout;
        loop {
            let body = self.next(deadline, method)?;
            if let Some(answer) = self.take_in(&body, Some(&id))? {
                return answer;
            }
        }
    }

    /// Sends the notification `method` with `params`.
    ///
    /// # Errors
    ///
    /// When the message cannot be written.
    pub fn notify(&mut self, method: &str, params: &Value<'_>) -> Result<(), EditorError> {
        self.frame
            .notification(method, |out| json::write(out, params));
        self.send()
    }

    /// Takes in what the server sends until `met` holds for the state.
    /// `wanted` says what that is, for the error.
    ///
    /// # Errors
    ///
    /// When the server hangs up or the time runs out first.
    pub fn wait_until<F>(&mut self, wanted: &str, met: F) -> Result<(), EditorError>
    where
        F: Fn(&State) -> bool,
    {
        let deadline = Instant::now() + self.timeout;
        while !met(&self.state) {
            let body = self.next(deadline, wanted)?;
            self.take_in(&body, None)?;
        }
        Ok(())
    }

    /// Takes in what the server has sent so far, without waiting for
    /// more. A caller that waits for something else than the server calls
    /// this now and then, so that the server gets its answers.
    ///
    /// # Errors
    ///
    /// When the server has hung up or sent what is no message.
    pub fn attend(&mut self) -> Result<(), EditorError> {
        loop {
            match self.incoming.try_recv() {
                Ok(read) => self.take_in(&read.map_err(EditorError::Read)?, None)?,
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => {
                    return Err(EditorError::Read(ReadError::Closed));
                }
            };
        }
    }

    /// Shuts the server down and waits for it to hang up.
    ///
    /// # Errors
    ///
    /// When the server refuses, or does not hang up in time.
    pub fn close(mut self) -> Result<(), EditorError> {
        self.call("shutdown", &Value::Null)?;
        self.notify("exit", &Value::Null)?;
        let deadline = Instant::now() + self.timeout;
        loop {
            match self.next(deadline, "the server to hang up") {
                Ok(body) => self.take_in(&body, None)?,
                // However the stream ends, the server is gone: gopls can
                // exit in the middle of a message.
                Err(EditorError::Read(_)) => return Ok(()),
                Err(error) => return Err(error),
            };
        }
    }

    /// Writes the message in the frame to the server.
    fn send(&mut self) -> Result<(), EditorError> {
        let sent = self.frame.send(&mut self.output);
        sent.and_then(|()| self.output.flush())
            .map_err(EditorError::Send)
    }

    /// The body of the next message of the server.
    fn next(&self, deadline: Instant, wanted: &str) -> Result<Vec<u8>, EditorError> {
        let left = deadline.saturating_duration_since(Instant::now());
        match self.incoming.recv_timeout(left) {
            Ok(read) => read.map_err(EditorError::Read),
            Err(RecvTimeoutError::Timeout) => Err(EditorError::Timeout(wanted.into())),
            Err(RecvTimeoutError::Disconnected) => Err(EditorError::Read(ReadError::Closed)),
        }
    }

    /// Takes in one message of the server: answers a call, notes a
    /// notification, and returns the answer to the call `awaited` if the
    /// message is that.
    fn take_in(
        &mut self,
        body: &[u8],
        awaited: Option<&Id<'_>>,
    ) -> Result<Option<Answer>, EditorError> {
        let message =
            jsonrpc::decode(body).map_err(|error| EditorError::Decode(Box::new(error)))?;
        match message {
            Message::Call(call) => self.answer(&call)?,
            Message::Notification(note) => self.state.note(&note.method, &parsed(note.params)?),
            Message::Response(response) if Some(&response.id) == awaited => {
                return Ok(Some(match response.error {
                    Some(ResponseError { code, message, .. }) => Err(EditorError::Call {
                        code,
                        message: message.into(),
                    }),
                    None => parsed(response.result).map(Value::into_owned),
                }));
            }
            // An answer to a call that is no longer waited for.
            Message::Response(_) => {}
        }
        Ok(None)
    }

    /// Answers a call of the server as upstream's test client does.
    fn answer(&mut self, call: &Call<'_>) -> Result<(), EditorError> {
        let params = parsed(call.params)?;
        self.state.note(&call.method, &params);
        let answer = match &*call.method {
            "workspace/configuration" => self.configuration(&params),
            "workspace/workspaceFolders" => Ok("[]".to_owned()),
            "window/showDocument" => Ok(r#"{"success":true}"#.to_owned()),
            "workspace/applyEdit" => Ok(self.apply_edit(params.into_owned())),
            "client/registerCapability"
            | "client/unregisterCapability"
            | "window/workDoneProgress/create"
            | "window/showMessageRequest"
            | "workspace/codeLens/refresh"
            | "workspace/inlayHint/refresh"
            | "workspace/diagnostic/refresh"
            | "workspace/foldingRange/refresh"
            | "workspace/inlineValue/refresh"
            | "workspace/semanticTokens/refresh"
            | "workspace/textDocumentContent/refresh" => Ok(String::new()),
            method => Err(ResponseError::method_not_found(method)),
        };
        match answer {
            Ok(result) => self.frame.result(&call.id, |out| out.push_str(&result)),
            Err(error) => self.frame.error(&call.id, &error),
        }
        self.send()
    }

    /// The answer to `workspace/configuration`: the settings for each item
    /// that asks for the section `gopls`, and null for any other.
    fn configuration(&self, params: &Value<'_>) -> Result<String, ResponseError<'static>> {
        let items = params
            .get("items")
            .and_then(Value::as_array)
            .unwrap_or_default();
        let mut answers = Vec::with_capacity(items.len());
        for item in items {
            if item.get("scopeUri").and_then(Value::as_str) == Some("") {
                return Err(ResponseError::new(0, "malformed ScopeURI \"\""));
            }
            let wanted = item.get("section").and_then(Value::as_str) == Some("gopls");
            answers.push(if wanted {
                self.settings.as_str()
            } else {
                "null"
            });
        }
        Ok(format!("[{}]", answers.join(",")))
    }

    /// The answer to `workspace/applyEdit`. The document changes are kept
    /// for the test and not made.
    fn apply_edit(&mut self, mut params: Value<'static>) -> String {
        let edit = params
            .as_object_mut()
            .and_then(|params| params.get_mut("edit"));
        let Some(edit) = edit.and_then(Value::as_object_mut) else {
            return r#"{"applied":true,"failedChange":0}"#.to_owned();
        };
        let changes = edit.get("changes").and_then(Value::as_object);
        if changes.is_some_and(|changes| !changes.is_empty()) {
            let why = r#""failureReason":"Edit.Changes is unsupported""#;
            return format!(r#"{{"applied":false,"failedChange":0,{why}}}"#);
        }
        if let Some(Value::Array(changes)) = edit.remove("documentChanges") {
            self.edits.extend(changes);
        }
        r#"{"applied":true,"failedChange":0}"#.to_owned()
    }
}
