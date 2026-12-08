//! Times `parse`, `File::parse` and `format` on `go.mod` files of two
//! sizes, and prints one line per case in the form of the `stopwatch`
//! crate. The work of a `parse` case is the lines of the tree, of a
//! `rules` case the requirements and replacements read, and of a `format`
//! case the bytes printed.
//!
//! The last two lines are not times. The three numbers of `retained/huge`
//! are the bytes of memory that the tree of a file with 200,000
//! requirements holds, and its work is the lines of that tree. Those of
//! `retained/rules` are the bytes that a `File` of the same text holds,
//! tree and directives, and its work is the directives.
//!
//! `tools/gobench` is the same program for Go's `modfile`, with the same
//! files and the same output.

use std::error::Error;
use std::fmt::{self, Write as _};
use std::fs;
use std::hint::black_box;
use std::io::{self, Write as _};

use gomodfile::{File, FileSyntax, Stmt, format, parse};

/// The requirements of a module of ordinary size.
const SMALL: usize = 24;

/// The requirements of a very large module.
const LARGE: usize = 2000;

/// The requirements of the file whose tree is weighed.
const HUGE: usize = 200_000;

/// A `go.mod` file with `requirements` lines in its `require` block, every
/// second one marked indirect and every eighth under a comment, and a
/// tenth as many replacements.
fn go_mod(requirements: usize) -> Result<Vec<u8>, fmt::Error> {
    let mut text = String::from(
        "// The module of the benchmark.\nmodule example.com/bench\n\ngo 1.27.0\n\n\
         toolchain go1.27.0\n\nrequire (\n",
    );
    for index in 0..requirements {
        if index % 8 == 7 {
            writeln!(text, "\t// Group {index}.")?;
        }
        let mark = if index % 2 == 1 { " // indirect" } else { "" };
        writeln!(text, "\texample.com/dep{index}/pkg v1.{index}.0{mark}")?;
    }
    text.push_str(")\n\nreplace (\n");
    for index in 0..requirements / 10 {
        writeln!(text, "\texample.com/dep{index}/pkg => ../dep{index}")?;
    }
    text.push_str(")\n");
    Ok(text.into_bytes())
}

/// How many lines of tokens a tree has.
fn lines(file: &FileSyntax) -> usize {
    let per_stmt = file.stmts().iter().map(|stmt| match stmt {
        Stmt::Comments(_) => 0,
        Stmt::Line(_) => 1,
        Stmt::Block(block) => block.lines.len(),
    });
    per_stmt.sum()
}

/// How many requirements and replacements a file has.
const fn directives(file: &File) -> usize {
    file.requires.len() + file.replaces.len()
}

/// Times the three functions on a file with `requirements` requirements.
fn measure(size: &str, requirements: usize) -> Result<(), Box<dyn Error>> {
    let text = go_mod(requirements)?;
    let file = parse("go.mod", &text)?;
    stopwatch::report(&format!("parse/{size}"), || {
        parse("go.mod", black_box(&text)).map_or(0, |file| lines(&file))
    })?;
    stopwatch::report(&format!("rules/{size}"), || {
        File::parse("go.mod", black_box(&text)).map_or(0, |file| directives(&file))
    })?;
    stopwatch::report(&format!("format/{size}"), || format(black_box(&file)).len())?;
    Ok(())
}

/// The memory the process holds, in bytes, as Linux reports it.
fn resident() -> Option<usize> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    let kilobytes: usize = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1024)
}

/// Prints how much the memory of the process grows when the tree of a
/// huge file is built and kept, and then how much more when a `File` of
/// the same text is. Prints nothing where the system does not report its
/// memory.
fn weigh() -> Result<(), Box<dyn Error>> {
    let text = go_mod(HUGE)?;
    let before = resident();
    let tree = parse("go.mod", &text)?;
    let between = resident();
    let file = File::parse("go.mod", &text)?;
    let after = resident();
    let counts = [lines(black_box(&tree)), directives(black_box(&file))];
    let marks = [before.zip(between), between.zip(after)];
    let mut out = io::stdout().lock();
    for ((name, count), mark) in ["huge", "rules"].into_iter().zip(counts).zip(marks) {
        if let Some(bytes) = mark.map(|(before, after)| after - before) {
            writeln!(out, "retained/{name}\t{bytes}\t{bytes}\t{bytes}\t{count}")?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    measure("small", SMALL)?;
    measure("large", LARGE)?;
    weigh()
}
