//! Why a step of a session failed.

use std::error::Error;
use std::fmt;

/// Why connecting or a call failed, in the words of the Go SDK's error
/// where the SDK has one for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionError(Box<str>);

/// An error that reads `message`.
pub fn failure<M: Into<Box<str>>>(message: M) -> SessionError {
    SessionError(message.into())
}

/// The error of the call of `method` that failed because of `why`.
pub fn calling<W: fmt::Display>(method: &str, why: W) -> SessionError {
    failure(format!("calling \"{method}\": {why}"))
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for SessionError {}
