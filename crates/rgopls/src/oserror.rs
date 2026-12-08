//! The errors of the system in Go's words.

use std::io::{self, ErrorKind};

/// The system's error `error` as Go words it: the text of the error
/// number, which starts in lower case there.
#[must_use]
pub fn worded(error: &io::Error) -> String {
    if error.kind() == ErrorKind::InvalidInput {
        return "invalid argument".into();
    }
    let text = error.to_string();
    let text = text.split(" (os error").next().unwrap_or_default();
    let mut letters = text.chars();
    let first = letters.next().map(|first| first.to_ascii_lowercase());
    first.into_iter().chain(letters).collect()
}

/// Go's error for the step `step` that failed with `error` on the file
/// at `path`: its `fs.PathError`.
#[must_use]
pub fn path_error(step: &str, path: &str, error: &io::Error) -> String {
    format!("{step} {path}: {}", worded(error))
}
