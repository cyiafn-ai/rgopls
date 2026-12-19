//! The parts of the Language Server Protocol that are about places in a
//! file, computed as gopls computes them: a port of the position, URI and
//! edit code of `golang.org/x/tools/gopls/internal/protocol`.
//!
//! The server and the test client both use it. A [`Position`] counts UTF-16
//! code units, the files are UTF-8, and a [`Mapper`] converts between the
//! two with one line table per file.

mod edit;
mod kinds;
mod lines;
#[cfg(test)]
mod lines_tests;
mod mapper;
mod place;
#[cfg(test)]
mod tests;
mod uri;

pub use edit::{Edit, EditError, TextEdit, apply, apply_text_edits};
pub use kinds::symbol_kind;
pub use lines::Lines;
pub use mapper::{MapError, Mapper};
pub use place::{Location, Position, Range};
pub use uri::{
    ParseError, UriError, base, cleaned, dir_path, parse_document_uri, path_of, push_uri,
    uri_from_path,
};
