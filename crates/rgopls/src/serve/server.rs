//! The server of one session: its state, and which function answers
//! which method. gopls's `server.server` behind `protocol.ServerHandler`
//! and the handshaker of `lsprpc`.

use std::collections::{BTreeMap, HashSet};
use std::env::consts::{ARCH, OS};
use std::fmt;
use std::io::Write;
use std::sync::Arc;

use gosyntax::literal::quote;
use jsonrpc::{Job, Reply, ResponseError};
use lsptypes::{Failure, Value};

use super::Setup;
use super::client::{Level, Link};
use super::codeaction;
use super::command;
use super::diagnostics::Told;
use super::folders::{self, Folder};
use super::fresh::Fresh;
use super::mcp;
use super::options::{Ability, Options};
use super::progress::Work;
use super::round::Round;
use super::semantic;
use super::session::Session;
use super::status::{self, Status};
use super::table;
use super::view::View;
use super::watch::Watched;
use super::wsymbol;
use super::{
    completion, definition, folding, format, handshake, highlight, hover, implementation, inlay,
    lifecycle, progress, references, rename, resolve, selection, symbols, sync, workspace,
};
use crate::gocommand::Surroundings;
use crate::platform;
use crate::settings::{Flag, Settings};
use crate::views::Build;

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

/// Reads into `settings` the settings in `text`, the JSON that an
/// editor sent, and returns what is refused of them.
pub fn heed(settings: &mut Settings, text: &[u8]) -> Option<String> {
    // Who decoded the message has read the text as JSON already.
    let wishes = json::parse(text).unwrap_or_default();
    settings.set(&wishes)
}

/// The server of one session.
#[derive(Debug)]
pub struct Server<W> {
    /// The connection to the editor.
    pub link: Arc<Link<W>>,
    /// The path of this program, which a handshake reports.
    pub executable: Box<str>,
    /// The environment of this program, which the `go` command is
    /// found by and started with.
    pub host: Surroundings,
    /// How far the session has come.
    pub state: State,
    /// What the editor can do.
    pub options: Options,
    /// The settings: gopls's defaults, and over them what the editor
    /// sent with its `initialize`.
    pub settings: Settings,
    /// What the user is shown once `initialized` comes: the settings
    /// that were refused before it. gopls's `notifications`.
    pub notices: Vec<String>,
    /// The folders the editor named with its `initialize`, which wait
    /// for `initialized`. gopls's `pendingFolders`.
    pub pending: Vec<Folder>,
    /// The files the editor has open.
    pub session: Session,
    /// The files the editor has changed. gopls's `changedFiles`.
    pub edited: HashSet<Box<str>>,
    /// The views, in the order they were made.
    pub views: Vec<View>,
    /// How many views were ever made. gopls counts them to name them.
    pub made: u32,
    /// How many loads of packages were started, which gopls counts to
    /// name them in its log.
    pub loads: u32,
    /// What is said of the files, by the URIs of the files.
    pub told: BTreeMap<Box<str>, Told>,
    /// How many changes to the files were taken in: gopls's
    /// modification id.
    pub changes: u64,
    /// The views that a change asked to diagnose and that have not
    /// been since, by their numbers, each with the number of the last
    /// such change: gopls's `viewsToDiagnose`.
    pub undiagnosed: Vec<(u32, u64)>,
    /// The diagnosis after the last change, while it is under way.
    pub round: Option<Round>,
    /// The first diagnoses of views that wait for the editor.
    pub fresh: Fresh,
    /// What the user is shown of the error of a load.
    pub status: Status,
    /// What build constraints are judged with: the build of this
    /// program.
    pub build: Build,
    /// What the editor was asked to watch.
    pub watched: Watched,
    /// What the editor calls itself.
    pub client: Box<str>,
    /// What the editor's side said about itself.
    pub peer: Peer,
    /// The exit code, once `exit` was called.
    pub left: Option<u8>,
}

impl<W: Write> Server<W> {
    /// The server of a session that has just connected over `link`, in
    /// the program that `setup` tells of.
    pub fn new(link: Arc<Link<W>>, setup: Setup) -> Self {
        let variable = |name: &str| {
            let value = setup.host.variable(name)?;
            Some(value.to_string_lossy().into_owned())
        };
        let build = Build::of((platform::goos(OS), platform::goarch(ARCH)), variable);
        Self {
            link,
            executable: setup.executable,
            host: setup.host,
            state: State::Created,
            options: Options::DEFAULT,
            settings: Settings::default(),
            notices: Vec::new(),
            pending: Vec::new(),
            session: Session::default(),
            edited: HashSet::new(),
            views: Vec::new(),
            made: 0,
            loads: 0,
            told: BTreeMap::new(),
            changes: 0,
            undiagnosed: Vec::new(),
            round: None,
            fresh: Fresh::default(),
            status: Status::Clear,
            build,
            watched: Watched::default(),
            client: Box::default(),
            peer: Peer::default(),
            left: None,
        }
    }

    /// Reads the settings in `text`, the JSON that an editor sent as its
    /// `initializationOptions` or in answer to `workspace/configuration`,
    /// and tells the user what is refused of them.
    pub fn configure(&mut self, text: &[u8]) {
        if let Some(refused) = heed(&mut self.settings, text) {
            self.tell_user(refused);
        }
    }

    /// Shows the user `text`: at once after `initialized`, when it
    /// comes before it, and never after `shutdown`. gopls's
    /// `eventuallyShowMessage`.
    pub fn tell_user(&mut self, text: String) {
        match self.state {
            State::Created | State::Initializing => self.notices.push(text),
            State::Initialized => self.link.show(Level::Error, &text),
            State::ShutDown => {}
        }
    }

    /// Whether the settings ask to hear of all work the server does,
    /// also of what gopls otherwise does in silence.
    pub const fn verbose(&self) -> bool {
        self.settings.flag(Flag::VERBOSE_WORK_DONE_PROGRESS)
    }

    /// Tells the editor that the work `title` starts, with `message`
    /// as its first news, if the settings ask to hear of all work. It
    /// returns the work, to be ended, and nothing if the connection
    /// ended meanwhile.
    pub fn start(&self, title: &str, message: &str) -> Option<Work> {
        if !self.verbose() {
            return Some(Work::Unsaid);
        }
        let reports = self.options.can(Ability::WorkDoneProgress);
        Work::start(&self.link, reports, title, message)
    }
}

impl<W: Write + Send + 'static> Server<W> {
    /// Handles the request `job` and returns its answer, or nothing when
    /// the session is over and there is none.
    pub fn handle(&mut self, job: &Job) -> Option<Reply> {
        if job.method() == mcp::ERRAND
            && let Some(errand) = self.link.errands.take(job.params())
        {
            errand(self);
            return Some(Ok(String::new()));
        }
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
        // gopls starts the work that shows the error of a load when the
        // editor has made the token for it, whatever else goes on.
        status::poll(self);
        if let Some(reply) = self.answer(method.name, params) {
            return Some(reply);
        }
        let function = quote(method.function);
        match method.name {
            "initialize" => Some(lifecycle::initialize(self, params)),
            "initialized" => lifecycle::initialized(self, job),
            "shutdown" => Some(Ok(lifecycle::shutdown(self))),
            "exit" => lifecycle::exit(self),
            "workspace/didChangeConfiguration" => workspace::did_change_configuration(self, job),
            "workspace/didChangeWatchedFiles" => sync::did_change_watched_files(self, job, params),
            "workspace/didChangeWorkspaceFolders" => folders::did_change(self, job, params),
            "textDocument/didOpen" => sync::did_open(self, job, params),
            "textDocument/didChange" => sync::did_change(self, job, params),
            "textDocument/didSave" => sync::did_save(self, job, params),
            "textDocument/didClose" => sync::did_close(self, job, params),
            "workspace/executeCommand" => command::executed(self, params),
            "window/workDoneProgress/cancel" => {
                let diagnosing = self.round.as_ref().and_then(Round::token);
                let live = [self.status.token(), diagnosing];
                Some(Err(progress::cancel(params, &live)))
            }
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

    /// The answer to a request `method` about the files with the
    /// parameters `params`, if it is one.
    fn answer(&mut self, method: &str, params: Option<Value<'_, '_>>) -> Option<Reply> {
        let answer = match method {
            "textDocument/foldingRange" => folding::ranges(self, params),
            "textDocument/formatting" => format::edits(self, params),
            "textDocument/selectionRange" => selection::ranges(self, params),
            "textDocument/documentSymbol" => symbols::symbols_of(self, params),
            "textDocument/documentHighlight" => highlight::highlights(self, params),
            "textDocument/definition" => definition::locations(self, params),
            "textDocument/typeDefinition" => definition::type_locations(self, params),
            "textDocument/codeAction" => codeaction::actions(self, params),
            "codeAction/resolve" => resolve::resolved(self, params),
            "command/resolve" => command::resolved(params),
            "textDocument/implementation" => implementation::locations(self, params),
            "textDocument/hover" => hover::shown(self, params),
            "textDocument/completion" => completion::listed(self, params),
            "textDocument/references" => references::locations(self, params),
            "textDocument/prepareRename" => rename::prepared(self, params),
            "textDocument/rename" => rename::renamed(self, params),
            "textDocument/semanticTokens/full" => semantic::full(self, params),
            "textDocument/semanticTokens/range" => semantic::range(self, params),
            "workspace/symbol" => wsymbol::symbols(self, params),
            "textDocument/inlayHint" => inlay::hints(self, params),
            _ => return None,
        };
        Some(answer)
    }
}
