//! `-mcp.listen`: gopls's `internal/mcp`, which serves the tools of
//! the editor's session over MCP beside it. The transport and the
//! protocol are `crates/mcp`; this module is the host it asks, and the
//! tools. A tool runs on the thread that answers the editor, as an
//! errand in the queue of its requests, so that it sees the session as
//! the requests before it left it.

mod search;
mod tools;
mod workspace;

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::io::{ErrorKind, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};

use jsonrpc::Request;
use mcp::{Done, Host, Implementation, Tool};

use super::client::Link;
use super::server::Server;
use super::stamp::http_date;
use crate::cli::Exit;

/// The method of the request that carries an errand, with its ticket
/// as its parameters. An editor that sends it with no ticket of an
/// errand gets what an unknown method gets.
pub const ERRAND: &str = "rgopls/errand";

/// What the thread that answers the editor does for MCP.
pub type Errand<W> = Box<dyn FnOnce(&mut Server<W>) + Send>;

/// The errands that wait in the queue, by their tickets, with the last
/// ticket given.
type Waiting<W> = (u64, HashMap<u64, Errand<W>>);

/// The errands that wait in the queue.
pub struct Errands<W> {
    waiting: Mutex<Waiting<W>>,
}

impl<W> Default for Errands<W> {
    fn default() -> Self {
        Self {
            waiting: Mutex::new((0, HashMap::new())),
        }
    }
}

impl<W> fmt::Debug for Errands<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        f.debug_struct("Errands")
            .field("waiting", &waiting.1.len())
            .finish()
    }
}

impl<W> Errands<W> {
    /// Takes the errand whose ticket is the text `params`, if one waits.
    pub fn take(&self, params: &[u8]) -> Option<Errand<W>> {
        let ticket: u64 = std::str::from_utf8(params).ok()?.parse().ok()?;
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.1.remove(&ticket)
    }

    /// Keeps `errand` and returns its ticket.
    fn put(&self, errand: Errand<W>) -> u64 {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.0 += 1;
        let ticket = waiting.0;
        waiting.1.insert(ticket, errand);
        ticket
    }
}

/// Queues `errand` behind the requests of the editor that wait.
fn send<W: Write>(link: &Link<W>, errand: Errand<W>) {
    let ticket = link.errands.put(errand).to_string();
    let request = Request {
        id: None,
        method: Cow::Borrowed(ERRAND),
        params: ticket.as_bytes(),
    };
    // Queuing a notification writes nothing to the editor.
    drop(link.queue.accept(&link.conn, &request));
}

/// The server of the editor's session, as the MCP server asks it.
pub struct Gopls<W> {
    link: Arc<Link<W>>,
}

impl<W> Gopls<W> {
    /// The host for the session that `link` connects.
    pub const fn new(link: Arc<Link<W>>) -> Self {
        Self { link }
    }
}

impl<W: Write + Send + 'static> Host for Gopls<W> {
    fn implementation(&self) -> Implementation {
        Implementation {
            name: "gopls",
            version: "v1.0.0",
        }
    }

    fn tools(&self) -> Vec<Tool> {
        let (answer, tools) = mpsc::channel();
        let errand: Errand<W> = Box::new(move |server| {
            // The session that asked may have ended meanwhile.
            drop(answer.send(tools::enabled(&server.settings)));
        });
        send(&self.link, errand);
        tools.recv().unwrap_or_default()
    }

    fn call(&self, tool: &'static str, arguments: &[u8], done: Done) {
        let arguments = arguments.to_vec();
        let errand: Errand<W> = Box::new(move |server| {
            done(tools::call(server, tool, &arguments));
        });
        send(&self.link, errand);
    }

    fn date(&self) -> String {
        http_date((self.link.now)())
    }
}

/// What gopls logs once it listens for MCP at `address`.
#[must_use]
pub fn listening(address: &str) -> String {
    format!("mcp.go:71: Gopls MCP server: listening on {address}\n")
}

/// What gopls logs when it stops serving MCP.
pub const EXITING: &str = "mcp.go:87: Gopls MCP server: exiting\n";

/// Listens for MCP at `address`, as gopls's `mcp.Serve` starts to, or
/// says why the program ends instead.
///
/// # Errors
///
/// An address that binds every interface implicitly, and one that
/// cannot be listened on, in Go's words where Rust's error tells them.
pub fn listen(address: &str) -> Result<TcpListener, Exit> {
    let failed = |why: String| Exit {
        code: 2,
        out: String::new(),
        err: format!("gopls: {why}\n"),
    };
    if address.starts_with(':') {
        return Err(failed(format!(
            "address {address} implicitly binds all network interfaces; please use an explicit host such as 0.0.0.0 (all interfaces) or localhost (safer)"
        )));
    }
    TcpListener::bind(address).map_err(|error| {
        let bind = |why: &str| format!("listen tcp {address}: bind: {why}");
        let kind = error.kind();
        let why = if kind == ErrorKind::AddrInUse {
            bind("address already in use")
        } else if kind == ErrorKind::AddrNotAvailable {
            bind("cannot assign requested address")
        } else if kind == ErrorKind::PermissionDenied {
            bind("permission denied")
        } else if !address.contains(':') {
            format!("listen tcp {address}: address {address}: missing port in address")
        } else {
            let host = address.rsplit_once(':').map_or(address, |(host, _)| host);
            format!("listen tcp: lookup {host}: no such host")
        };
        failed(why)
    })
}
