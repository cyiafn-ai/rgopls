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
use super::table::{self, Method};
use super::{handshake, lifecycle};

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

/// What the editor can do, of the things the server asks it for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Whether it lets the server register for changes to files.
    pub dynamic_watched_files: bool,
    /// Whether it answers `workspace/configuration` and lets the server
    /// register for changes to its settings. gopls asks for both before
    /// it registers.
    pub dynamic_configuration: bool,
}

impl Options {
    /// gopls's defaults, which hold until `initialize`: an editor that
    /// can do everything.
    pub const DEFAULT: Self = Self {
        dynamic_watched_files: true,
        dynamic_configuration: true,
    };
    /// An editor whose `initialize` announced none of it.
    pub const BARE: Self = Self {
        dynamic_watched_files: false,
        dynamic_configuration: false,
    };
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
    /// What the editor's side said about itself.
    pub peer: Peer,
    /// The exit code, once `exit` was called.
    pub left: Option<u8>,
}

/// The error for parameters that do not fit `method`. gopls decodes
/// them into the method's Go type before it calls the method, also when
/// it does not have the method, and answers what Go's decoder says.
fn misfit(method: &Method, params: &[u8]) -> Option<ResponseError<'static>> {
    match lsptypes::decode(method.kind()?, params) {
        Err(Failure::Error(text)) => Some(ResponseError::parse(&text)),
        // gopls dies of the parameters that end in `Failure::Panic`.
        // The server here carries on to the method instead.
        Ok(_) | Err(Failure::Panic) => None,
    }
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
        if let Some(wrong) = misfit(method, job.params()) {
            return Some(Err(wrong));
        }
        let function = quote(method.function);
        match method.name {
            "initialize" => Some(lifecycle::initialize(self)),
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
