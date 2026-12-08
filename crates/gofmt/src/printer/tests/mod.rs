//! The printer against Go's own tests and against what Go records.

mod deep;
mod files;
mod ported;

use gosyntax::parser::{Mode as ParseMode, parse_file};

use super::{Source, print_file};
use crate::Config;
use crate::tests::limited;

/// Go's `go/printer` test data.
const TESTDATA: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../third_party/go/src/go/printer/testdata"
);

/// Reads a file of Go's test data.
fn testdata(name: &str) -> Vec<u8> {
    std::fs::read(format!("{TESTDATA}/{name}")).unwrap()
}

/// `src` as the printer writes it, or the first parse error.
fn format(src: &[u8], config: Config) -> Result<Vec<u8>, String> {
    let src = src.to_vec();
    limited(move || {
        let parsed = parse_file(&src, ParseMode::PARSE_COMMENTS);
        if let Some(error) = parsed.errors.first() {
            return Err(format!("parse: offset {}: {}", error.pos, error.message));
        }
        let source = Source {
            src: &src,
            tree: &parsed.tree,
            lines: &parsed.lines,
        };
        print_file(config, source).map_err(|error| error.to_string())
    })
}
