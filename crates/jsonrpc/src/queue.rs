//! The order in which requests are handled, and the cancelling of one.
//!
//! This is Go's `handler.go` with the handlers gopls puts around its
//! server, `protocol.Handlers` and `protocol.ServerHandler`. The thread
//! that reads gives every request to [`Queue::accept`] and goes on
//! reading, so a `$/cancelRequest` is seen while an earlier request is
//! still handled. Other threads take the requests with [`Queue::next`],
//! one at a time and in the order they arrived.

use std::borrow::Borrow;
use std::cmp::Ordering as Order;
use std::collections::{BTreeSet, VecDeque};
use std::io::{self, Write};
use std::mem;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::cancel;
use crate::conn::{Conn, locked};
use crate::id::Id;
use crate::message::{Request, ResponseError};

/// The method of the notification that cancels a call.
const CANCEL: &str = "$/cancelRequest";

/// The deepest nesting of arrays and objects that Go's encoder of JSON
/// writes.
const MAX_DEPTH: usize = 10_000;

/// What gopls logs for a result that is too deep to encode.
const TOO_DEEP: &str = "jsonrpc2 async message delivery failed: exceeded max depth";

/// What gopls logs for a result that it can encode, in a response that
/// is one level too deep.
const RESPONSE_TOO_DEEP: &str = "jsonrpc2 async message delivery failed: marshaling message: json: error calling MarshalJSON for type *jsonrpc2.Response: marshaling notification: json: error calling MarshalJSON for type *jsontext.Value: exceeded max depth";

/// What a handler makes of a request: the result as JSON text, which is
/// `null` when empty, or the error. A notification gets no answer, so
/// what its handler returns is dropped.
pub type Reply = Result<String, ResponseError<'static>>;

/// The requests that have arrived and are not answered yet.
#[derive(Debug)]
pub struct Queue {
    state: Mutex<State>,
    /// Told when a request may start, and when the queue closes.
    turn: Condvar,
}

#[derive(Debug)]
struct State {
    /// The requests that have not started, oldest first.
    waiting: VecDeque<Job>,
    /// The calls that a `$/cancelRequest` can still reach: from arrival
    /// to answer, one for an id. There are few at a time, until an
    /// editor sends thousands at once. A tree finds one among few as
    /// fast as a list does, and one among thousands in a few steps.
    calls: BTreeSet<Held>,
    /// Whether a request has started and has neither been answered nor
    /// released. The next one waits for it.
    busy: bool,
    /// How many threads wait for a request. With none there is nobody
    /// to wake, which saves a system call for each request that arrives
    /// while another is handled.
    idle: usize,
    closed: bool,
}

/// What the queue and the handler of a call share.
#[derive(Debug)]
struct Call {
    id: Id<'static>,
    cancelled: AtomicBool,
}

/// A call that can still be cancelled. It is found by its id alone, so
/// two calls with the same id are the same entry, as in Go's map.
#[derive(Debug)]
struct Held(Arc<Call>);

impl<'a> Borrow<Id<'a>> for Held {
    fn borrow(&self) -> &Id<'a> {
        &self.0.id
    }
}

impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Order::Equal
    }
}

impl Eq for Held {}

impl PartialOrd for Held {
    fn partial_cmp(&self, other: &Self) -> Option<Order> {
        Some(self.cmp(other))
    }
}

impl Ord for Held {
    fn cmp(&self, other: &Self) -> Order {
        self.0.id.cmp(&other.0.id)
    }
}

/// One request, from its arrival to its answer.
#[derive(Debug)]
pub struct Job {
    /// What makes this a call. A notification has none.
    call: Option<Arc<Call>>,
    method: Box<str>,
    params: Box<[u8]>,
    /// Whether the next request may start before this one is answered.
    released: bool,
}

impl Job {
    /// The id to answer with, if the request is a call.
    #[must_use]
    pub fn id(&self) -> Option<&Id<'static>> {
        self.call.as_ref().map(|call| &call.id)
    }

    /// The method to invoke.
    #[must_use]
    pub fn method(&self) -> &str {
        &self.method
    }

    /// The parameters as JSON text, or nothing when the request had none
    /// or had `null`.
    #[must_use]
    pub fn params(&self) -> &[u8] {
        &self.params
    }

    /// Whether a `$/cancelRequest` has named this call. This is the
    /// context of a Go handler being done: a handler that takes long
    /// looks at it now and then, and gives up when it is set. A
    /// notification is never cancelled.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        let cancelled = |call: &Arc<Call>| call.cancelled.load(Ordering::Relaxed);
        self.call.as_ref().is_some_and(cancelled)
    }
}

impl State {
    /// Whether a thread that waits for a request has something to do.
    fn is_ready(&self) -> bool {
        self.closed || !(self.busy || self.waiting.is_empty())
    }

    /// The request that may start now, if one may.
    fn start(&mut self) -> Option<Job> {
        if self.closed || self.busy {
            return None;
        }
        let job = self.waiting.pop_front()?;
        self.busy = true;
        Some(job)
    }
}

impl Queue {
    /// A queue with no request in it.
    #[must_use]
    pub const fn new() -> Self {
        let state = State {
            waiting: VecDeque::new(),
            calls: BTreeSet::new(),
            busy: false,
            idle: 0,
            closed: false,
        };
        Self {
            state: Mutex::new(state),
            turn: Condvar::new(),
        }
    }

    /// Takes a request that arrived on `conn`. This is what the thread
    /// that reads calls for each one, and it never waits for a handler.
    ///
    /// A `$/cancelRequest` is dealt with at once: the call it names is
    /// marked, whether it waits or is being handled, and if the message
    /// is itself a call it is answered `null`. Parameters that name no
    /// id are answered with the parse error of gopls. Every other
    /// request joins the queue.
    ///
    /// # Errors
    ///
    /// Returns the error of the writer when an answer could not be sent.
    pub fn accept<W: Write>(&self, conn: &Conn<W>, request: &Request<'_>) -> io::Result<()> {
        if request.method != CANCEL {
            self.push(request);
            return Ok(());
        }
        let named = cancel::named(request.params).map(|id| self.cancel(&id));
        let Some(id) = &request.id else {
            return Ok(());
        };
        match named {
            Ok(()) => conn.result(id, |_| ()),
            Err(detail) => conn.error(id, &ResponseError::parse(&detail)),
        }
    }

    /// Adds `request` behind the ones that wait.
    fn push(&self, request: &Request<'_>) {
        let call = request.id.clone().map(|id| {
            let (id, cancelled) = (id.into_owned(), AtomicBool::new(false));
            Arc::new(Call { id, cancelled })
        });
        let job = Job {
            call: call.clone(),
            method: request.method.as_ref().into(),
            params: request.params.into(),
            released: false,
        };
        let mut state = locked(&self.state);
        if let Some(call) = call {
            // Go keeps one entry for an id: the last call that came
            // with it.
            state.calls.replace(Held(call));
        }
        state.waiting.push_back(job);
        self.wake(state);
    }

    /// Marks the call `id` as cancelled, if it is not answered yet.
    fn cancel(&self, id: &Id<'_>) {
        let state = locked(&self.state);
        if let Some(Held(call)) = state.calls.get(id) {
            call.cancelled.store(true, Ordering::Relaxed);
        }
    }

    /// Unlocks the state, and wakes a thread that waits in
    /// [`Queue::next`] if a request may start. Only one may at a time,
    /// so one thread is enough.
    fn wake(&self, state: MutexGuard<'_, State>) {
        let waited_for = state.idle > 0 && state.is_ready();
        drop(state);
        if waited_for {
            self.turn.notify_one();
        }
    }

    /// Waits for the request whose turn it is and returns it. The request
    /// before it has been answered or released by then. Give every
    /// request back with [`Queue::finish`]: the next one waits for that.
    ///
    /// Returns nothing once the queue is closed.
    #[must_use]
    pub fn next(&self) -> Option<Job> {
        self.wait(None)
    }

    /// The same, waiting no longer than `time`: nothing is returned if
    /// no request may start by then.
    #[must_use]
    pub fn next_within(&self, time: Duration) -> Option<Job> {
        self.wait(Some(time))
    }

    /// Waits until a request may start or the queue closes, for at most
    /// `limit` if there is one, and returns the request that may start.
    fn wait(&self, limit: Option<Duration>) -> Option<Job> {
        let mut state = locked(&self.state);
        let busy = |state: &mut State| !state.is_ready();
        state.idle += 1;
        state = match limit {
            None => {
                let woken = self.turn.wait_while(state, busy);
                woken.unwrap_or_else(PoisonError::into_inner)
            }
            Some(time) => {
                let woken = self.turn.wait_timeout_while(state, time, busy);
                woken.unwrap_or_else(PoisonError::into_inner).0
            }
        };
        state.idle -= 1;
        state.start()
    }

    /// Lets the next request start before `job` is answered. This is
    /// Go's `jsonrpc2.Async`, for a request that takes long and does not
    /// change what later requests see.
    pub fn release(&self, job: &mut Job) {
        self.settle(job, false);
    }

    /// Ends the turn of `job`, unless it has ended already. If the job
    /// is `answered`, its call is also forgotten: after this no
    /// `$/cancelRequest` reaches it, so its mark is final. What is
    /// forgotten is the entry for its id, which need not be this call:
    /// in Go the answer to any call with an id removes the entry.
    fn settle(&self, job: &mut Job, answered: bool) {
        let mut state = locked(&self.state);
        if let (true, Some(call)) = (answered, &job.call) {
            state.calls.remove(&call.id);
        }
        if !mem::replace(&mut job.released, true) {
            state.busy = false;
        }
        self.wake(state);
    }

    /// Answers `job` on `conn` with what its handler made of it, and
    /// lets the next request start.
    ///
    /// A call that was cancelled is answered with the error of gopls for
    /// that, also when its handler made a result. An error of the
    /// handler is sent as it is. A result that Go's encoder of JSON
    /// refuses, because it is too deep, is not sent at all, as in gopls:
    /// then this returns what gopls logs instead.
    ///
    /// # Errors
    ///
    /// Returns the error of the writer.
    pub fn finish<W: Write>(
        &self,
        conn: &Conn<W>,
        mut job: Job,
        reply: Reply,
    ) -> io::Result<Option<&'static str>> {
        self.settle(&mut job, true);
        let Some(call) = job.call.as_deref() else {
            return Ok(None);
        };
        match reply {
            Ok(_) if job.is_cancelled() => conn.error(&call.id, &ResponseError::cancelled()),
            Ok(result) => {
                // Go encodes the result first, and then the response
                // around it, one level deeper.
                let depth = json::depth(result.as_bytes());
                if depth > MAX_DEPTH {
                    return Ok(Some(TOO_DEEP));
                }
                if depth == MAX_DEPTH {
                    return Ok(Some(RESPONSE_TOO_DEEP));
                }
                conn.result(&call.id, |out| out.push_str(&result))
            }
            Err(error) => conn.error(&call.id, &error),
        }
        .map(|()| None)
    }

    /// Handles requests with `handler` in the order they arrived, until
    /// the queue is closed or `handler` returns nothing, which ends the
    /// work without an answer and with the turn taken, as gopls's `exit`
    /// does.
    ///
    /// `handler` gets a request that was cancelled before its turn like
    /// any other. gopls's `protocol.ServerHandler` answers such a
    /// request with [`ResponseError::cancelled`] and does nothing else,
    /// and its handlers for other methods run all the same.
    ///
    /// # Errors
    ///
    /// Returns the error of the writer, with which handling stops.
    pub fn work<W, H>(&self, conn: &Conn<W>, mut handler: H) -> io::Result<()>
    where
        W: Write,
        H: FnMut(&mut Job) -> Option<Reply>,
    {
        while let Some(mut job) = self.next() {
            let Some(reply) = handler(&mut job) else {
                break;
            };
            self.finish(conn, job, reply)?;
        }
        Ok(())
    }

    /// Whether the queue was closed: what tells a wait that ran out
    /// of time from one that has nothing more to wait for.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        locked(&self.state).closed
    }

    /// Makes [`Queue::next`] return nothing, now and for every thread
    /// that waits in it. Requests that have not started stay where they
    /// are.
    pub fn close(&self) {
        locked(&self.state).closed = true;
        self.turn.notify_all();
    }
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Queue, locked};

    /// A thread counts as waiting only while it waits: a count that
    /// stays up costs a system call for every request after it.
    #[test]
    fn a_thread_that_gave_up_waiting_is_not_woken() {
        let queue = Queue::new();
        assert!(queue.next_within(Duration::ZERO).is_none());
        assert_eq!(locked(&queue.state).idle, 0);
    }

    /// A wait that ran out of time left the queue open, and a closed
    /// queue says so.
    #[test]
    fn a_closed_queue_is_told_from_one_without_requests() {
        let queue = Queue::new();
        assert!(queue.next_within(Duration::ZERO).is_none());
        assert!(!queue.is_closed());
        queue.close();
        assert!(queue.next_within(Duration::ZERO).is_none());
        assert!(queue.is_closed());
    }
}
