//! The server of one session: its state, and which function answers
//! which method. gopls's `server.server` behind `protocol.ServerHandler`
//! and the handshaker of `lsprpc`.

use std::fmt;
use std::io::Write;
use std::sync::Arc;

use gosyntax::literal::quote;
use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::Failure;

use super::client::Link;
use super::options::Options;
use super::table;
use super::{handshake, lifecycle};
use crate::settings::Settings;

/// How far the session has come. gopls's `serverState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    /// Nothing has happened yet.
    Created,
    /// `initialize` was called.
    Initializing,
    /// `initialized` was called.
    Initialized,
    /// `shutdown` was called.
    ShutDown,
}

/// Writes the state as gopls's errors name it.
impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Created => "created",
            Self::Initializing => "initializing",
            Self::Initialized => "initialized",
            Self::ShutDown => "shutDown",
        })
    }
}

/// What the last `gopls/handshake` said about the editor's side, which
/// `gopls/sessions` reports.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Peer {
    /// Where the editor's side logs.
    pub logfile: String,
    /// Where it serves debug pages.
    pub debug_addr: String,
}

/// The server of one session.
#[derive(Debug)]
pub struct Server<W> {
    /// The connection to the editor.
    pub link: Arc<Link<W>>,
    /// The path of this program, which a handshake reports.
    pub executable: Box<str>,
    /// How far the session has come.
    pub state: State,
    /// What the editor can do.
    pub options: Options,
    /// The settings: gopls's defaults, and over them what the editor
    /// sent with its `initialize`.
    pub settings: Settings,
    /// What the user is shown once `initialized` has come: the settings
    /// that were refused before it. gopls's `notifications`.
    pub notices: Vec<String>,
    /// What the editor's side said about itself.
    pub peer: Peer,
    /// The exit code, once `exit` was called.
    pub left: Option<u8>,
}

impl<W: Write> Server<W> {
    /// The server of a session that has just connected over `link`, in
    /// the program at the path `executable`.
    pub fn new(link: Arc<Link<W>>, executable: Box<str>) -> Self {
        Self {
            link,
            executable,
            state: State::Created,
            options: Options::DEFAULT,
            settings: Settings::default(),
            notices: Vec::new(),
            peer: Peer::default(),
            left: None,
        }
    }

    /// Handles the request `job` and returns its answer, or nothing when
    /// the session is over and there is none.
    pub fn handle(&mut self, job: &Job) -> Option<Reply> {
        match job.method() {
            "gopls/handshake" => return Some(handshake::handshake(self, job.params())),
            "gopls/sessions" => return Some(Ok(handshake::sessions(self))),
            _ => {}
        }
        // Everything below is behind gopls's `protocol.ServerHandler`,
        // which does not start a request that is already cancelled.
        if job.is_cancelled() {
            return Some(Err(ResponseError::cancelled()));
        }
        let Some(method) = table::method(job.method()) else {
            return Some(Err(ResponseError::method_not_found(job.method())));
        };
        // gopls decodes the parameters into the Go type of the method
        // before it calls the method, also when it does not have the
        // method, and answers what Go's decoder says if they do not fit.
        let decoded = method
            .kind()
            .map(|kind| lsptypes::decode(kind, job.params()));
        let params = match &decoded {
            Some(Err(Failure::Error(text))) => return Some(Err(ResponseError::parse(text))),
            Some(Ok(tree)) => Some(tree.root()),
            // gopls dies of the parameters that end in `Failure::Panic`.
            // The server here carries on to the method without them.
            Some(Err(Failure::Panic)) | None => None,
        };
        let function = quote(method.function);
        match method.name {
            "initialize" => Some(lifecycle::initialize(self, params)),
            "initialized" => lifecycle::initialized(self, job),
            "shutdown" => Some(Ok(lifecycle::shutdown(self))),
            "exit" => lifecycle::exit(self),
            _ if method.implemented => {
                let message = format!("rgopls: the method {function} is not built yet");
                Some(Err(ResponseError::new(0, message)))
            }
            _ => {
                let message = format!("JSON RPC method not found: {function} not yet implemented");
                Some(Err(ResponseError::new(
                    ResponseError::METHOD_NOT_FOUND,
                    message,
                )))
            }
        }
    }
}
