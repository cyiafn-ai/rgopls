//! `gopls serve` over the standard streams: one editor, one session.
//!
//! Two threads serve it. One reads what the editor sends, answers a
//! `$/cancelRequest` itself and queues every other request. The other
//! takes the requests one by one and answers them. This is gopls's
//! `lsprpc.StreamServer` with `protocol.Handlers` in front, which
//! `crates/jsonrpc` holds as its `Queue`.

mod capabilities;
mod client;
mod diagnostics;
mod folders;
mod handshake;
mod lifecycle;
mod options;
mod progress;
mod server;
mod session;
mod stamp;
mod sync;
mod table;
#[cfg(test)]
mod tests;
mod version;
mod workspace;

use std::ffi::OsString;
use std::io::{BufReader, Read, Write};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::SystemTime;

use jsonrpc::{Conn, Queue, ReadError, Reader, Stop};

use crate::cli::{self, Assigned, Exit, Run};

use client::Link;
use server::Server;

/// What a server needs to know from the program around it.
#[derive(Clone, Debug)]
pub struct Setup {
    /// The path of the program, which a handshake reports.
    pub executable: Box<str>,
    /// The clock that log messages are stamped by.
    pub now: fn() -> SystemTime,
    /// The value of `PATH`, where the `go` command is looked for.
    pub path: Option<OsString>,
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
    let is_set = |given: &&Assigned<'_>| {
        !given.flag.names.contains(&"mode") && given.value.to_string() != given.flag.default
    };
    let given = chosen.flags.iter().find(is_set)?;
    Some(Exit {
        code: 1,
        out: String::new(),
        err: format!("rgopls: the flag -{} is not built yet\n", given.name),
    })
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

/// Answers the requests in the queue of `link`, in the program that
/// `setup` tells of, until `exit` is one of
/// them, and reports the exit code that it asks for. When the work ends
/// because the connection did, the thread that reads reports.
fn work<W>(link: &Arc<Link<W>>, setup: Setup, done: &Sender<Exit>)
where
    W: Write + Send + 'static,
{
    let mut server = Server::new(Arc::clone(link), setup);
    let worked = link.queue.work(&link.conn, |job| server.handle(job));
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
pub fn run<R, W>(input: R, output: W, setup: Setup) -> Exit
where
    R: Read + Send + 'static,
    W: Write + Send + 'static,
{
    let link = Arc::new(Link {
        conn: Conn::new(output),
        queue: Queue::new(),
        now: setup.now,
    });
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
