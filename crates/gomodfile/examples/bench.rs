//! Times `parse`, `File::parse` and `format` on `go.mod` files of two
//! sizes, and prints one line per case in the form of the `stopwatch`
//! crate. The work of a `parse` case is the lines of the tree, of a
//! `rules` case the requirements and replacements read, and of a `format`
//! case the bytes printed.
//!
//! The `drop`, `replace` and `flip` cases are the edits gopls makes, each
//! with the parse before it and the format after it: a requirement
//! dropped, a replacement pointed elsewhere, and one requirement made
//! direct. Their work is the bytes printed.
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

use gomodfile::{File, FileSyntax, ModuleAt, Require, Requirement, Stmt, format, parse};

/// The requirements of a module of ordinary size.
const SMALL: usize = 24;

/// The requirements of a very large module.
const LARGE: usize = 2000;

/// The requirements of the file whose tree is weighed.
const HUGE: usize = 200_000;

/// The digits in the number of a requirement of a file whose lines are in
/// order: with leading zeros the order of the numbers is the order of the
/// bytes.
const TIDY: usize = 6;

/// A `go.mod` file with `requirements` lines in its `require` block, every
/// second one marked indirect and every eighth under a comment, and a
/// tenth as many replacements. The number in a module path has at least
/// `width` digits.
fn go_mod(requirements: usize, width: usize) -> Result<Vec<u8>, fmt::Error> {
    let mut text = String::from(
        "// The module of the benchmark.\nmodule example.com/bench\n\ngo 1.27.0\n\n\
         toolchain go1.27.0\n\nrequire (\n",
    );
    for index in 0..requirements {
        if index % 8 == 7 {
            writeln!(text, "\t// Group {index}.")?;
        }
        let mark = if index % 2 == 1 { " // indirect" } else { "" };
        writeln!(
            text,
            "\texample.com/dep{index:0width$}/pkg v1.{index}.0{mark}"
        )?;
    }
    text.push_str(")\n\nreplace (\n");
    for index in 0..requirements / 10 {
        writeln!(
            text,
            "\texample.com/dep{index:0width$}/pkg => ../dep{index}"
        )?;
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

/// The path of the requirement `index` of a file in order.
fn tidy_path(index: usize) -> String {
    format!("example.com/dep{index:0TIDY$}/pkg")
}

/// A module path, or a directory, at no version.
const fn unversioned(path: &[u8]) -> ModuleAt<'_> {
    ModuleAt { path, version: b"" }
}

/// The requirements of `file`, with the one of the module at `path` the
/// other way about: direct for indirect.
fn flipped<'file>(file: &'file File, path: &[u8]) -> Vec<Requirement<'file>> {
    let requirement = |require: &Require| {
        let module = ModuleAt {
            path: file.syntax.text(require.module.path),
            version: file.syntax.text(require.module.version),
        };
        Requirement {
            module,
            indirect: require.indirect != (module.path == path),
        }
    };
    file.requires.iter().map(requirement).collect()
}

/// Times the three edits that gopls makes, each from the bytes of the
/// file to the bytes of the edited file, on a file with `requirements`
/// requirements that is in the order the go command keeps one in. gopls
/// asks for the requirements of the file it has read before, so `flip`
/// takes them from such a file.
fn edit(size: &str, requirements: usize) -> Result<(), Box<dyn Error>> {
    let text = go_mod(requirements, TIDY)?;
    let read = File::parse("go.mod", &text)?;
    let middle = tidy_path(requirements / 2);
    stopwatch::report(&format!("drop/{size}"), || {
        File::parse("go.mod", black_box(&text)).map_or(0, |mut file| {
            file.drop_require(middle.as_bytes());
            file.cleanup();
            format(&file.syntax).len()
        })
    })?;
    let replaced = tidy_path(requirements / 20);
    stopwatch::report(&format!("replace/{size}"), || {
        File::parse("go.mod", black_box(&text)).map_or(0, |mut file| {
            file.add_replace(unversioned(replaced.as_bytes()), unversioned(b"../moved"));
            file.cleanup();
            format(&file.syntax).len()
        })
    })?;
    stopwatch::report(&format!("flip/{size}"), || {
        let Ok(mut file) = File::parse("go.mod", black_box(&text)) else {
            return 0;
        };
        let set = file.set_require(&flipped(&read, middle.as_bytes()));
        set.map_or(0, |()| format(&file.syntax).len())
    })?;
    Ok(())
}

/// Times the three functions on a file with `requirements` requirements.
fn measure(size: &str, requirements: usize) -> Result<(), Box<dyn Error>> {
    let text = go_mod(requirements, 0)?;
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
    let text = go_mod(HUGE, 0)?;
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
    edit("small", SMALL)?;
    edit("large", LARGE)?;
    weigh()
}
