//! One end of a connection: Go's `conn.go`. It numbers the calls this end
//! makes, hands each response to the call that waits for it, and hands
//! each request that arrives to a handler.

use std::io::{self, BufRead, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::decode::decode;
use crate::fault::{CallError, Stop};
use crate::frame::Frame;
use crate::id::Id;
use crate::message::{Message, Request, Response, ResponseError};
use crate::read::Reader;

/// How a call ended: with the result as JSON text, which is empty when
/// the response had none or had `null`, or without one.
pub type Outcome = Result<Vec<u8>, CallError>;

/// One end of a connection. It writes to `W`, and reads when
/// [`Conn::serve`] or [`Conn::receive`] is given a reader.
///
/// Threads share an end by reference: any of them may notify, call and
/// answer, while one of them serves.
#[derive(Debug)]
pub struct Conn<W> {
    /// Where messages go. The lock keeps the bytes of two messages apart.
    out: Mutex<Out<W>>,
    /// The calls this end has made. A call that waits for its answer
    /// shares them, to take itself off the list when it is given up.
    calls: Arc<Mutex<Calls>>,
}

/// The writer and the frame every message is written into.
#[derive(Debug)]
struct Out<W> {
    to: W,
    frame: Frame,
}

/// The calls of one end.
#[derive(Debug)]
struct Calls {
    /// The id of the last call. Ids count up from 1, as Go's do.
    last: i64,
    /// The calls without an answer yet. There are few at a time, so a
    /// list is searched faster than a map.
    waiting: Vec<Waiting>,
    /// Whether the end has stopped reading, so that no answer can come.
    closed: bool,
}

/// One call without an answer yet.
#[derive(Debug)]
struct Waiting {
    id: i64,
    answer: Sender<Outcome>,
}

/// A call that was sent and may not have its answer yet.
///
/// Dropping it gives up on the answer: a response that comes later is
/// dropped, as one with an unknown id is.
#[derive(Debug)]
pub struct Pending {
    calls: Arc<Mutex<Calls>>,
    id: i64,
    answer: Receiver<Outcome>,
}

/// Locks `mutex`. A thread that panicked with the lock leaves nothing
/// half done that the next holder could not use: a frame is rewritten
/// whole, and the list of calls changes in one step.
pub fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<W: Write> Conn<W> {
    /// An end that writes to `to` and has made no call.
    pub fn new(to: W) -> Self {
        let frame = Frame::new();
        let calls = Calls {
            last: 0,
            waiting: Vec::new(),
            closed: false,
        };
        Self {
            out: Mutex::new(Out { to, frame }),
            calls: Arc::new(Mutex::new(calls)),
        }
    }

    /// Sends a notification. `params` appends the parameters as JSON
    /// text; if it appends nothing they are `null`. It runs while this
    /// end is locked for writing, so it must not send on it.
    ///
    /// # Errors
    ///
    /// Returns the error of the writer.
    pub fn notify<F>(&self, method: &str, params: F) -> io::Result<()>
    where
        F: FnOnce(&mut String),
    {
        self.send(|frame| frame.notification(method, params))
    }

    /// Sends a call and returns without waiting for the answer. `params`
    /// is as for [`Conn::notify`].
    ///
    /// # Errors
    ///
    /// Returns [`CallError::Closed`] if this end has stopped reading, and
    /// [`CallError::Send`] with the error of the writer.
    pub fn begin<F>(&self, method: &str, params: F) -> Result<Pending, CallError>
    where
        F: FnOnce(&mut String),
    {
        let (answer, receiver) = mpsc::channel();
        let id = {
            let mut calls = locked(&self.calls);
            if calls.closed {
                return Err(CallError::Closed);
            }
            calls.last = calls.last.wrapping_add(1);
            let id = calls.last;
            calls.waiting.push(Waiting { id, answer });
            id
        };
        let pending = Pending {
            calls: Arc::clone(&self.calls),
            id,
            answer: receiver,
        };
        self.send(|frame| frame.call(&Id::number(id), method, params))
            .map_err(CallError::Send)?;
        Ok(pending)
    }

    /// Takes the id of the next call and makes none. Go's `Call` does
    /// this when it is cancelled before it has written anything: the id
    /// is used up, and gopls then cancels it by that id all the same.
    pub fn skip(&self) -> i64 {
        let mut calls = locked(&self.calls);
        calls.last = calls.last.wrapping_add(1);
        calls.last
    }

    /// Sends a call and waits for its answer, which another thread must
    /// be serving this end to receive. `params` is as for
    /// [`Conn::notify`].
    ///
    /// # Errors
    ///
    /// Returns what [`Conn::begin`] and [`Pending::wait`] return.
    pub fn call<F>(&self, method: &str, params: F) -> Outcome
    where
        F: FnOnce(&mut String),
    {
        self.begin(method, params)?.wait()
    }

    /// Answers the call `id` with a result. `result` appends it as JSON
    /// text; if it appends nothing the result is `null`. It runs while
    /// this end is locked for writing, so it must not send on it.
    ///
    /// # Errors
    ///
    /// Returns the error of the writer.
    pub fn result<F>(&self, id: &Id<'_>, result: F) -> io::Result<()>
    where
        F: FnOnce(&mut String),
    {
        self.send(|frame| frame.result(id, result))
    }

    /// Answers the call `id` with an error.
    ///
    /// # Errors
    ///
    /// Returns the error of the writer.
    pub fn error(&self, id: &Id<'_>, error: &ResponseError<'_>) -> io::Result<()> {
        self.send(|frame| frame.error(id, error))
    }

    /// Writes one message with `write` and sends it.
    fn send<F>(&self, write: F) -> io::Result<()>
    where
        F: FnOnce(&mut Frame),
    {
        let mut out = locked(&self.out);
        let Out { to, frame } = &mut *out;
        write(frame);
        let sent = frame.send(to);
        drop(out);
        sent
    }

    /// Reads one message and deals with it: a request goes to `handler`,
    /// and a response to the call with its id, or nowhere if no call
    /// waits for it.
    ///
    /// The handler runs before the next message is read. A handler that
    /// waits for the answer to a call of its own therefore waits for
    /// ever.
    ///
    /// # Errors
    ///
    /// Returns why there was no message. Go's connection ends on each of
    /// these, and gopls with it.
    pub fn receive<R, H>(&self, from: &mut Reader<R>, mut handler: H) -> Result<(), Stop>
    where
        R: BufRead,
        H: FnMut(&Request<'_>),
    {
        let body = from.read().map_err(Stop::Read)?;
        let (id, method, params) = match decode(body).map_err(Stop::Decode)? {
            Message::Call(call) => (Some(call.id), call.method, call.params),
            Message::Notification(note) => (None, note.method, note.params),
            Message::Response(response) => {
                self.answer(response);
                return Ok(());
            }
        };
        handler(&Request { id, method, params });
        Ok(())
    }

    /// Deals with every message from `from` until [`Conn::close`] is
    /// called, which a handler does to end the connection.
    ///
    /// # Errors
    ///
    /// Returns why reading stopped, after closing this end.
    /// [`crate::ReadError::Closed`] is the other side closing the stream.
    pub fn serve<R, H>(&self, from: &mut Reader<R>, mut handler: H) -> Result<(), Stop>
    where
        R: BufRead,
        H: FnMut(&Request<'_>),
    {
        while !locked(&self.calls).closed {
            self.receive(from, &mut handler)
                .inspect_err(|_| self.close())?;
        }
        Ok(())
    }

    /// Ends the wait of every call with [`CallError::Closed`], refuses
    /// new calls, and makes [`Conn::serve`] return after the message it
    /// is dealing with. It does not interrupt a read. This end can still
    /// notify and answer.
    pub fn close(&self) {
        let mut calls = locked(&self.calls);
        calls.closed = true;
        calls.waiting.clear();
    }

    /// Hands `response` to the call that waits for it. Go keys its calls
    /// by id, and every call has a number, so a response whose id is a
    /// string answers none.
    fn answer(&self, response: Response<'_>) {
        let Some(id) = response.id.as_number() else {
            return;
        };
        let mut calls = locked(&self.calls);
        let at = calls.waiting.iter().position(|call| call.id == id);
        let waiting = at.map(|at| calls.waiting.swap_remove(at));
        drop(calls);
        let Some(waiting) = waiting else {
            return;
        };
        let outcome = match response.error {
            Some(error) => Err(CallError::Refused(Box::new(error.into_owned()))),
            None => Ok(response.result.to_vec()),
        };
        // The caller may have given up between the two steps.
        drop(waiting.answer.send(outcome));
    }
}

impl Pending {
    /// The id the call was sent with, which a `$/cancelRequest` names.
    #[must_use]
    pub const fn id(&self) -> i64 {
        self.id
    }

    /// Waits for the answer.
    ///
    /// # Errors
    ///
    /// Returns [`CallError::Refused`] with the error the other side
    /// answered with, and [`CallError::Closed`] if the connection ended
    /// first. Go's call waits for ever then.
    pub fn wait(self) -> Outcome {
        self.answer.recv().unwrap_or(Err(CallError::Closed))
    }

    /// Waits for the answer for at most `time`, and returns nothing if it
    /// has not come.
    #[must_use]
    pub fn wait_for(&self, time: Duration) -> Option<Outcome> {
        match self.answer.recv_timeout(time) {
            Ok(outcome) => Some(outcome),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err(CallError::Closed)),
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        locked(&self.calls)
            .waiting
            .retain(|call| call.id != self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::{Conn, locked};

    /// Go's `Call` deletes its entry when it returns, however it ends.
    #[test]
    fn a_call_that_is_given_up_is_forgotten() {
        let conn = Conn::new(Vec::new());
        let first = conn.begin("a", |_| ()).unwrap();
        let second = conn.begin("b", |_| ()).unwrap();
        assert_eq!((first.id(), second.id()), (1, 2));
        drop(first);
        let left: Vec<i64> = locked(&conn.calls).waiting.iter().map(|c| c.id).collect();
        assert_eq!(left, [2]);
    }

    #[test]
    fn a_skipped_id_is_not_used_again() {
        let conn = Conn::new(Vec::new());
        assert_eq!(conn.skip(), 1);
        assert_eq!(conn.begin("a", |_| ()).unwrap().id(), 2);
        assert_eq!(conn.skip(), 3);
        assert!(
            locked(&conn.out)
                .to
                .windows(6)
                .any(|part| part == b"\"id\":2")
        );
    }
}
