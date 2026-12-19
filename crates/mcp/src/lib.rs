//! The Model Context Protocol over HTTP and server-sent events, the
//! transport gopls serves with `-mcp.listen`: a client, and a server.
//!
//! [`Client::connect`] and [`Session::call_tool`] send what the client of
//! the Go SDK sends when gopls's marker tests use it, and report a
//! failure in the SDK's words. [`Stub`] is a server for tests, and
//! [`watch()`] finds the address a server logs.

mod client;
mod content;
mod fault;
mod http;
mod methods;
mod schema;
mod serve;
mod session;
mod sse;
mod stub;
#[cfg(test)]
mod tests;
mod watch;
#[cfg(test)]
mod wire_tests;

pub use client::{Client, Pending, Session};
pub use content::Content;
pub use fault::SessionError;
pub use serve::serve;
pub use session::{Done, Host, Implementation, Tool};
pub use stub::{Script, Stub};
pub use watch::watch;
