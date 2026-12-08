//! Scripted arrivals at a queue: the comparison with the handlers gopls
//! puts around its server.
//!
//! A script has one step a line. `in BODY` is a framed message that
//! arrives, and `open` lets the handler that has waited longest at the
//! gate go on. `../../tools/gofixtures/queue.go` runs the same scripts
//! through gopls's `protocol.Handlers` and `protocol.ServerHandler`,
//! with a handler that answers by method as [`Floor::run`] does here.
//!
//! The script runs on one thread: a handler that would wait in Go is
//! set aside here with its request, and is taken up again by the step
//! that ends its wait.

use std::io::Write;
use std::time::Duration;

use gosyntax::literal::{quote, quote_bytes};

use super::super::{Conn, Job, Queue, Reader, Reply, ResponseError, Stop};
use super::framed;

/// Where a request is.
enum Slot {
    /// It has arrived and has not started.
    Queued,
    /// Its handler waits at the gate.
    Gated(Job),
    /// Its handler waits to be cancelled.
    Waiting(Job),
    /// Its answer is sent, or it needed none.
    Done,
}

/// The requests of one script, in the order they arrived.
struct Floor<'c, W> {
    conn: &'c Conn<W>,
    queue: Queue,
    slots: Vec<Slot>,
    /// How many requests have started. They start in the order they
    /// arrived, so this is also the slot of the next one.
    started: usize,
}

/// The parameters as the result that echoes them.
fn echo(job: &Job) -> String {
    String::from_utf8_lossy(job.params()).into_owned()
}

impl<W: Write> Floor<'_, W> {
    /// Sends the answer of the request in `slot`.
    fn finish(&mut self, slot: usize, job: Job, reply: Reply) {
        self.queue.finish(self.conn, job, reply).unwrap();
        self.slots[slot] = Slot::Done;
    }

    /// Handles a request whose turn it is, by its method, up to where
    /// its handler would wait.
    fn run(&mut self, mut job: Job) {
        let slot = self.started;
        self.started += 1;
        if job.is_cancelled() {
            return self.finish(slot, job, Err(ResponseError::cancelled()));
        }
        let reply = match job.method() {
            "echo" => Ok(echo(&job)),
            "fail" => Err(ResponseError::new(0, "it failed")),
            "gate" | "async" => {
                if job.method() == "async" {
                    self.queue.release(&mut job);
                }
                self.slots[slot] = Slot::Gated(job);
                return;
            }
            "wait" | "late" => {
                self.slots[slot] = Slot::Waiting(job);
                return;
            }
            other => Err(ResponseError::method_not_found(other)),
        };
        self.finish(slot, job, reply);
    }

    /// Takes the request out of the first slot that `ends` holds for.
    fn take<F: Fn(&Slot) -> bool>(&mut self, ends: F) -> Option<(usize, Job)> {
        let slot = self.slots.iter().position(ends)?;
        match std::mem::replace(&mut self.slots[slot], Slot::Done) {
            Slot::Gated(job) | Slot::Waiting(job) => Some((slot, job)),
            Slot::Queued | Slot::Done => None,
        }
    }

    /// The message `body` arrives. A request gets its slot, and the
    /// queue gets the request.
    fn arrive(&mut self, body: &[u8]) -> Result<(), Stop> {
        let (conn, queue, slots) = (self.conn, &self.queue, &mut self.slots);
        conn.receive(&mut Reader::new(&*framed(body)), |request| {
            slots.extend((request.method != "$/cancelRequest").then_some(Slot::Queued));
            queue.accept(conn, request).unwrap();
        })
    }

    /// Lets the handler that has waited longest at the gate go on.
    fn open(&mut self) {
        if let Some((slot, job)) = self.take(|slot| matches!(slot, Slot::Gated(_))) {
            let reply = Ok(echo(&job));
            self.finish(slot, job, reply);
        }
    }

    /// Does what happens without a further step: a handler that waited
    /// to be cancelled answers, and every request whose turn has come
    /// is handled.
    fn settle(&mut self) {
        let cancelled = |slot: &Slot| matches!(slot, Slot::Waiting(job) if job.is_cancelled());
        if let Some((slot, job)) = self.take(cancelled) {
            let reply = match job.method() {
                "wait" => Err(ResponseError::new(0, "context canceled")),
                _ => Ok(echo(&job)),
            };
            self.finish(slot, job, reply);
        }
        while let Some(job) = self.queue.next_within(Duration::ZERO) {
            self.run(job);
        }
    }

    /// Where each request is, in the words of the recorder.
    fn states(&self) -> String {
        let name = |slot: &Slot| match slot {
            Slot::Queued => " queued",
            Slot::Gated(_) => " gated",
            Slot::Waiting(_) => " waiting",
            Slot::Done => " done",
        };
        self.slots.iter().map(name).collect()
    }
}

/// The answer for a script in the form that `tools/gofixtures` writes for
/// Go with `-queues`: the bytes this end sent, where each request is in
/// the end, and the error that ended the connection, or `-`.
fn queue(script: &[u8]) -> String {
    let mut out = Vec::new();
    let conn = Conn::new(&mut out);
    let mut floor = Floor {
        conn: &conn,
        queue: Queue::new(),
        slots: Vec::new(),
        started: 0,
    };
    let mut end = None;
    for line in script.split(|&byte| byte == b'\n') {
        if line == b"open" {
            floor.open();
        } else if let (Some(body), None) = (line.strip_prefix(b"in "), &end) {
            end = floor.arrive(body).err();
        }
        floor.settle();
    }
    let states = floor.states();
    drop(floor);
    drop(conn);
    let end = end.map_or_else(|| "-".into(), |end| quote(&end.to_string()));
    format!("out {}\nslots{states}\nend {end}", quote_bytes(&out))
}

/// Every seed of the recorder gets the answer Go gave. The file is written
/// by `tools/gofixtures` with `-queues -seeds`.
#[test]
fn the_seeds_get_the_answers_of_go() {
    let recorded = include_bytes!("queues.tsv");
    assert_eq!(recorded::compare(recorded, queue), Ok(59));
}

/// With `JSONRPC_QUEUES` naming the file that `tools/gofixtures` writes
/// with `-queues`, every script there gets the answer Go gave.
#[test]
fn queues_agree_with_go() {
    let count = recorded::compare_file("JSONRPC_QUEUES", queue).unwrap();
    assert!(count.is_none_or(|count| count > 40_000), "{count:?}");
}
