//! Times formatting on the Go files named on the command line, and prints
//! one line per case in the form of the `stopwatch` crate.
//!
//! `format/<file>` is what gopls does to format a file: parse the text,
//! sort the imports and print the tree. `print/<file>` prints a tree that
//! is already parsed, with gofmt's settings and without the sort. The work
//! of both is the bytes of the answer.
//!
//! One kind of line is not a time. The three numbers of `grown`, which
//! comes first and is printed for the first file alone, are the bytes by
//! which the most memory the process has held grew while that file was
//! formatted. Name the largest file first.
//!
//! `tools/gobench` is the same program for Go's `go/format` and
//! `go/printer`, with the same output.

use std::error::Error;
use std::hint::black_box;
use std::io;

use gofmt::{Config, Source, print_file, source};
use gosyntax::parser::{Mode, parse_file};

/// The length of what formatting `src` gives, and 0 where it fails.
fn formatted(src: &[u8]) -> usize {
    source(src).map_or(0, |out| out.len())
}

/// Times the cases of one file.
fn measure(name: &str, src: &[u8]) -> io::Result<()> {
    stopwatch::report(&format!("format/{name}"), || formatted(black_box(src)))?;
    let parsed = parse_file(src, Mode::PARSE_COMMENTS);
    let tree = Source {
        src,
        tree: &parsed.tree,
        lines: &parsed.lines,
    };
    stopwatch::report(&format!("print/{name}"), || {
        print_file(Config::GOFMT, black_box(tree)).map_or(0, |out| out.len())
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    stopwatch::files(|first, name, src| {
        if first {
            stopwatch::grow(|| formatted(black_box(src)))?;
        }
        measure(name, src)
    })
}
