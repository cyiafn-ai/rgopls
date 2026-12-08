//! Test expectations written as comments: a port of
//! `golang.org/x/tools/internal/expect`.
//!
//! A comment that starts with `//@` or `/*@` holds a comma-separated list of
//! notes, each a name and an optional argument list, such as
//! `//@ diag("x", re"undefined"), loc(here, "x")`. Every gopls marker test is
//! Go source annotated this way, and [`parse`] reads the notes of one file.

mod extract;
mod fault;
mod grammar;
mod note;
#[cfg(test)]
mod tests;
mod tokens;

pub use fault::ParseError;
pub use note::{Arg, Named, Note};

/// The notes of the file `filename` with the bytes `content`, in the order
/// of the file, as Go's `expect.Parse` returns them.
///
/// The extension of `filename` says how comments are found: `.go` and `.s`
/// files are scanned as Go, `.mod` and `.work` files are read as Go reads
/// them, and any other file has no notes.
///
/// # Errors
///
/// A note that does not follow the grammar, or a `.mod` or `.work` file Go
/// rejects.
pub fn parse(filename: &str, content: &[u8]) -> Result<Vec<Note>, ParseError> {
    let comments = extract::comments(filename, content)?;
    let mut notes = Vec::new();
    for comment in &comments {
        let Some(adjusted) = extract::adjusted_note(&comment.text) else {
            continue;
        };
        grammar::parse(comment.start + adjusted.offset, adjusted.text, &mut notes)?;
    }
    Ok(notes)
}
