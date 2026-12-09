//! The types gopls decodes the parameters of requests into, and Go's
//! `json.Unmarshal` into them.
//!
//! gopls decodes the parameters of a request before it looks at
//! anything else, and a value of the wrong kind anywhere in them is the
//! answer to the request. So the server here decodes them the same
//! way: [`decode()`] gives the [`Tree`] Go would have, or Go's error.

mod decode;
mod fault;
pub mod gofmt;
mod schema;
mod special;
mod stream;
mod table;
#[cfg(test)]
mod tests;
mod time;
mod tree;

pub use decode::decode;
pub use fault::Failure;
pub use schema::{Field, Shape, Type, TypeId};
pub use stream::Stream;
pub use tree::{Tree, Value};
