//! The error a test editor reports.

use std::error::Error;
use std::fmt;
use std::io;

use json::SyntaxError;
use jsonrpc::{DecodeError, ReadError};

/// Why the editor could not do what it was asked.
#[derive(Debug)]
pub enum EditorError {
    /// The server could not be started.
    Start(io::Error),
    /// A message could not be written to the server.
    Send(io::Error),
    /// No message could be read from the server. `ReadError::Closed` is a
    /// server that hung up.
    Read(ReadError),
    /// The server sent something that is not a message.
    Decode(Box<DecodeError>),
    /// The server sent parameters or a result that is not JSON, or the
    /// capabilities of the test are not.
    Json(SyntaxError),
    /// The server answered a call with an error.
    Call {
        /// The code of the error.
        code: i64,
        /// Its message.
        message: Box<str>,
    },
    /// The server did not send what the editor waits for in time. This
    /// says what that is.
    Timeout(Box<str>),
    /// A file of the working directory could not be read.
    File(io::Error),
    /// The settings of the test have an `env`, which belongs in the
    /// environment of the test.
    EnvInSettings,
}

impl fmt::Display for EditorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(error) => write!(f, "starting the server: {error}"),
            Self::Send(error) => write!(f, "writing to the server: {error}"),
            Self::Read(error) => write!(f, "reading from the server: {error}"),
            Self::Decode(error) => write!(f, "reading from the server: {error}"),
            Self::Json(error) => write!(f, "not JSON: {error}"),
            Self::Call { code, message } => write!(f, "the server answered {code}: {message}"),
            Self::Timeout(wanted) => write!(f, "timed out waiting for {wanted}"),
            Self::File(error) => write!(f, "reading a file: {error}"),
            Self::EnvInSettings => f.write_str("the settings must not have an env"),
        }
    }
}

impl Error for EditorError {}
