//! JSON-RPC 2.0 as gopls speaks it: the messages, and the `Content-Length`
//! framing that the Language Server Protocol puts around each one.
//!
//! This is the wire half of Go's `golang.org/x/tools/internal/jsonrpc2`.
//! [`decode()`] accepts and rejects what Go's `DecodeMessage` does, with the
//! same error text, [`Frame`] writes the bytes Go's `json.Marshal` writes
//! for a message, and [`Reader`] reads headers as Go's header stream does.
//!
//! A decoded [`Message`] borrows from the bytes it was read from. Its
//! parameters, result and error data are the JSON text as it was written,
//! which the caller parses only if it needs them.

mod decode;
mod fault;
mod frame;
mod id;
mod message;
mod read;
#[cfg(test)]
mod tests;

pub use decode::decode;
pub use fault::{DecodeError, Mismatch, ReadError};
pub use frame::Frame;
pub use id::{Id, Quoted};
pub use message::{Call, Message, Notification, Response, ResponseError};
pub use read::Reader;
