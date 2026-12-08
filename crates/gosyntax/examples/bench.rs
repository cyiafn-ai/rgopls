//! Times the scanner and the parser on the Go files named on the command
//! line, and prints one line per case in the form of the `stopwatch`
//! crate.
//!
//! `scan/<file>` reads every token, and its work is the tokens. `parse/<file>`
//! builds the tree in the mode gopls parses in, comments and all errors, and
//! its work is the identifiers of the tree.
//!
//! Two kinds of line are not times. The three numbers of `retained/<file>`
//! are the bytes of heap that the tree and the line table of the file hold
//! once it is parsed. Those of `grown`, which comes first and is printed for
//! the first file alone, are the bytes by which the most memory the process
//! has held grew while that file was parsed: what the parse needs at its
//! peak. Name the largest file first.
//!
//! `tools/gobench` is the same program for Go's `go/scanner` and
//! `go/parser`, with the same output.

use std::env;
use std::error::Error;
use std::fs;
use std::hint::black_box;
use std::io;
use std::path::Path;

use gosyntax::ast::Ident;
use gosyntax::parser::{Mode, Parsed, parse_file};
use gosyntax::scanner::{self, Scanner};
use gosyntax::token::Token;
use stopwatch::{memory, weigh};

/// The mode gopls parses a file in.
fn mode() -> Mode {
    Mode::PARSE_COMMENTS | Mode::ALL_ERRORS
}

/// How many tokens `src` has.
fn tokens(src: &[u8]) -> usize {
    let mut scanner = Scanner::new(src, scanner::Mode::ScanComments);
    let mut count = 0;
    while scanner.scan().token != Token::Eof {
        count += 1;
    }
    count
}

/// How many identifiers a tree has.
fn identifiers(parsed: &Parsed) -> usize {
    parsed.tree.all::<Ident>().len()
}

/// The bytes of heap that `parsed` holds.
const fn retained(parsed: &Parsed) -> usize {
    parsed.tree.heap_bytes() + parsed.lines.capacity() * size_of::<u32>()
}

/// Prints how much the peak memory of the process grows while `src` is
/// parsed. Prints nothing where the system does not report its memory.
fn grow(src: &[u8]) -> io::Result<()> {
    let before = memory("VmHWM:");
    let parsed = parse_file(black_box(src), mode());
    let after = memory("VmHWM:");
    let work = identifiers(black_box(&parsed));
    match before.zip(after) {
        Some((before, after)) => weigh("grown", after - before, work),
        None => Ok(()),
    }
}

/// Times the cases of one file.
fn measure(name: &str, src: &[u8]) -> io::Result<()> {
    stopwatch::report(&format!("scan/{name}"), || tokens(black_box(src)))?;
    stopwatch::report(&format!("parse/{name}"), || {
        identifiers(&parse_file(black_box(src), mode()))
    })?;
    let parsed = parse_file(src, mode());
    weigh(
        &format!("retained/{name}"),
        retained(&parsed),
        identifiers(&parsed),
    )
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut first = true;
    for path in env::args_os().skip(1) {
        let src = fs::read(&path)?;
        if first {
            grow(&src)?;
            first = false;
        }
        let name = Path::new(&path).file_name().unwrap_or(path.as_os_str());
        measure(&name.to_string_lossy(), &src)?;
    }
    Ok(())
}
