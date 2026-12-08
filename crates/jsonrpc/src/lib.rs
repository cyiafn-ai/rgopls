//! JSON-RPC 2.0 as gopls speaks it: the messages, the `Content-Length`
//! framing that the Language Server Protocol puts around each one, and
//! the connection that sends and receives them.
//!
//! This is Go's `golang.org/x/tools/internal/jsonrpc2`.
//! [`decode()`] accepts and rejects what Go's `DecodeMessage` does, with the
//! same error text, [`Frame`] writes the bytes Go's `json.Marshal` writes
//! for a message, [`Reader`] reads headers as Go's header stream does,
//! [`Conn`] numbers calls, matches responses and ends as Go's `Conn` does,
//! and [`Queue`] orders and cancels requests as gopls's handlers do.
//!
//! A decoded [`Message`] borrows from the bytes it was read from. Its
//! parameters, result and error data are the JSON text as it was written,
//! which the caller parses only if it needs them.

mod cancel;
mod conn;
mod decode;
mod fault;
mod frame;
mod id;
mod message;
mod queue;
mod read;
#[cfg(test)]
mod tests;

pub use conn::{Conn, Outcome, Pending};
pub use decode::{decode, is_name};
pub use fault::{CallError, DecodeError, Mismatch, Place, ReadError, Stop};
pub use frame::Frame;
pub use id::{Id, Quoted};
pub use message::{Call, Message, Notification, Request, Response, ResponseError};
pub use queue::{Job, Queue, Reply};
pub use read::Reader;
