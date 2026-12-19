//! `gopls serve` over the standard streams: one editor, one session.
//!
//! Two threads serve it. One reads what the editor sends, answers a
//! `$/cancelRequest` itself and queues every other request. The other
//! takes the requests one by one and answers them, and between them
//! diagnoses what the changes to the files leave to diagnose. This is
//! gopls's `lsprpc.StreamServer` with `protocol.Handlers` in front,
//! which `crates/jsonrpc` holds as its `Queue`.

mod around;
mod capabilities;
mod changed;
mod checking;
mod client;
mod codeaction;
mod command;
mod completion;
mod constrained;
mod correspond;
mod definition;
mod dependents;
mod diagnose;
mod diagnostics;
mod fix;
mod folders;
mod folding;
mod format;
mod fresh;
mod handshake;
mod head;
mod highlight;
mod hover;
mod implementation;
mod inlay;
mod items;
mod lifecycle;
mod loading;
mod location;
mod lookup;
mod mcp;
mod options;
mod orphans;
mod overlay;
mod package_references;
mod packages;
mod parses;
mod progress;
mod references;
mod rename;
mod resolve;
mod round;
mod selection;
mod semantic;
mod server;
mod session;
mod stamp;
mod status;
mod symbols;
mod sync;
mod table;
#[cfg(test)]
mod tests;
mod unimported;
mod unowned;
mod view;
mod watch;
mod workspace;
mod wsymbol;

use std::io::{self, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Instant, SystemTime};

use jsonrpc::{Conn, Queue, ReadError, Reader, Stop};

use crate::cli::{self, Assigned, Exit, Run};
use crate::gocommand::Surroundings;

use client::{Level, Link};
pub use mcp::{EXITING, listen, listening};
use mcp::{Errands, Gopls};
use server::Server;

/// What a server needs to know from the program around it.
#[derive(Clone, Debug)]
pub struct Setup {
    /// The path of the program, which a handshake reports.
    pub executable: Box<str>,
    /// The clock that log messages are stamped by.
    pub now: fn() -> SystemTime,
    /// The environment of the program, which the `go` command is
    /// found by and started with.
    pub host: Surroundings,
}

/// Why the server does not start for the command line `chosen`, if it
/// does not.
///
/// gopls's `serve` takes no arguments, and of its flags only `-mode`,
/// which does nothing, is built here. A flag that is given the value it
/// has anyway changes nothing either.
#[must_use]
pub fn refusal(chosen: &Run<'_>) -> Option<Exit> {
    if !chosen.args.is_empty() {
        let args = chosen.args.join(" ");
        let message = format!("server does not take arguments, got [{args}]");
        return Some(cli::refuse(chosen.command, &message));
    }
    let built = ["mode", "mcp.listen"];
    let is_set = |given: &&Assigned<'_>| {
        !built.iter().any(|name| given.flag.names.contains(name)) && given.is_set()
    };
    let given = chosen.flags.iter().find(is_set)?;
    Some(cli::not_built(&format!("the flag -{}", given.name)))
}

/// The address the command line `chosen` asks to serve MCP at, if it
/// asks: the last value of `-mcp.listen` that is not empty.
#[must_use]
pub fn mcp_address<'a>(chosen: &Run<'a>) -> Option<&'a str> {
    let given = chosen.flags.iter().rev();
    let mut named = given.filter(|given| given.flag.names.contains(&"mcp.listen"));
    match named.next()?.value {
        cli::Value::Text(address) if !address.is_empty() => Some(address),
        cli::Value::Text(_) | cli::Value::Bool(_) | cli::Value::Duration(_) => None,
    }
}

/// The exit after the connection ended with `stop`. gopls ends with
/// success when its input ends between two messages, and otherwise says
/// why it could not go on.
fn ended(stop: &Stop) -> Exit {
    let finished = matches!(stop, Stop::Read(ReadError::Closed | ReadError::NoBody));
    let (code, err) = if finished {
        (0, String::new())
    } else {
        (2, format!("gopls: {stop}\n"))
    };
    Exit {
        code,
        out: String::new(),
        err,
    }
}

/// Reads what the editor sends on `input` until that fails, and reports
/// the exit that follows from the failure.
fn read<R: Read, W: Write>(link: &Link<W>, input: R, done: &Sender<Exit>) {
    let mut from = Reader::new(BufReader::new(input));
    let stopped = link.conn.serve(&mut from, |request| {
        // gopls logs an answer that it could not write, and reads on.
        drop(link.queue.accept(&link.conn, request));
    });
    if let Err(stop) = stopped {
        // Nobody is left to hear it once the server has ended otherwise.
        if done.send(ended(&stop)).is_err() {
            return;
        }
    }
    link.queue.close();
}

/// Answers the requests in the queue of `link` with `server` until
/// `exit` is one of them or the queue is closed, and diagnoses between
/// them what the changes to the files leave to diagnose: a request
/// that waits goes first.
fn serve<W>(link: &Link<W>, server: &mut Server<W>) -> io::Result<()>
where
    W: Write + Send + 'static,
{
    loop {
        let left = |due: Instant| due.saturating_duration_since(Instant::now());
        let look = status::due(server);
        let due = server.round.as_ref().map(|round| round.due(look));
        let due = due.into_iter().chain(server.fresh.due(look));
        let due = due.chain(look).min();
        let job = due.map_or_else(
            || link.queue.next(),
            |due| link.queue.next_within(left(due)),
        );
        match job {
            Some(job) => {
                let Some(reply) = server.handle(&job) else {
                    return Ok(());
                };
                if let Some(failed) = link.queue.finish(&link.conn, job, reply)? {
                    link.log(Level::Error, failed);
                }
            }
            None if link.queue.is_closed() => return Ok(()),
            None => {
                status::look(server);
                round::step(server);
                fresh::step(server);
            }
        }
    }
}

/// Answers the requests in the queue of `link`, in the program that
/// `setup` tells of, until `exit` is one of them, and reports the exit
/// code that it asks for. When the work ends because the connection
/// did, the thread that reads reports.
fn work<W>(link: &Arc<Link<W>>, setup: Setup, done: &Sender<Exit>)
where
    W: Write + Send + 'static,
{
    let mut server = Server::new(Arc::clone(link), setup);
    let worked = serve(link, &mut server);
    let (code, err) = match (worked, server.left) {
        (Ok(()), Some(code)) => (code, String::new()),
        (Ok(()), None) => return,
        // gopls dies of the signal for a closed pipe.
        (Err(error), _) => (2, format!("gopls: {error}\n")),
    };
    let exit = Exit {
        code,
        out: String::new(),
        err,
    };
    // The reader may have ended the program first.
    if done.send(exit).is_err() {
        link.queue.close();
    }
}

/// Serves the editor that writes to `input` and reads from `output`,
/// and returns how the program is to end: after `exit`, when the input
/// ends, or when it holds something that is no message.
///
/// The threads that serve are left behind. The one that reads ends when
/// `input` does.
pub fn run<R, W>(input: R, output: W, setup: Setup, mcp: Option<TcpListener>) -> Exit
where
    R: Read + Send + 'static,
    W: Write + Send + 'static,
{
    let link = Arc::new(Link {
        conn: Conn::new(output),
        queue: Queue::new(),
        now: setup.now,
        errands: Errands::default(),
    });
    if let Some(listener) = mcp {
        let host = Arc::new(Gopls::new(Arc::clone(&link)));
        thread::spawn(move || ::mcp::serve(&listener, host));
    }
    let (done, verdict) = mpsc::channel();
    let (reading, heard) = (Arc::clone(&link), done.clone());
    thread::spawn(move || read(&reading, input, &heard));
    thread::spawn(move || work(&link, setup, &done));
    verdict.recv().unwrap_or(Exit {
        code: 0,
        out: String::new(),
        err: String::new(),
    })
}
