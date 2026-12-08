//! How a marker test ended.

use fake::EditorError;

/// How a marker test ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The server did all the test asks.
    Passed,
    /// The test does not run here, as upstream would not run it. This
    /// says why.
    Skipped(String),
    /// The test needs something this runner does not have yet. This names
    /// it.
    Unsupported(String),
    /// The test failed. These are the reasons, in the order found.
    Failed(Vec<String>),
}

/// Why a marker stops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Halt {
    /// The marker reports this and the test goes on with the next one.
    Error(String),
    /// The test cannot go on.
    Fatal(String),
}

impl From<EditorError> for Halt {
    /// An error of the editor stops the test for good.
    fn from(error: EditorError) -> Self {
        Self::Fatal(error.to_string())
    }
}

/// Tells an error that a marker may expect, which is the inner result,
/// from one that ends the test.
pub fn soft<T>(done: Result<T, Halt>) -> Result<Result<T, String>, Halt> {
    match done {
        Ok(value) => Ok(Ok(value)),
        Err(Halt::Error(error)) => Ok(Err(error)),
        Err(fatal @ Halt::Fatal(_)) => Err(fatal),
    }
}
