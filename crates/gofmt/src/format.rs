//! Go's `go/format`: a source text formatted as gofmt formats it.

use std::fmt;

use gosyntax::parser::{Mode as ParseMode, Parsed, parse_file};
use gosyntax::scanner::adjusted_error;
use gounicode::{lossy, trim_space};

use crate::Config;
use crate::imports::Sorted;
use crate::printer::{Root, Source, TooDeep, print, print_file};

/// Why a source is not formatted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// The source has syntax errors: Go's text of the list of them, as
    /// `scanner.ErrorList.Error` writes it. For a part of a file their
    /// places are in the text that Go parses: the part after `package
    /// p;`, or in `package p; func _() {` and `}`.
    Syntax(String),
    /// The source nests deeper than can be printed here. Go has no such
    /// error: its stacks grow.
    TooDeep,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(text) => f.write_str(text),
            Self::TooDeep => TooDeep.fmt(f),
        }
    }
}

impl std::error::Error for FormatError {}

impl From<TooDeep> for FormatError {
    fn from(_: TooDeep) -> Self {
        Self::TooDeep
    }
}

/// What Go puts before a list of declarations to parse it as a file.
const PACKAGE: &[u8] = b"package p;";

/// What Go puts before a list of statements to parse it as a file. A
/// `}` on a line of its own follows the list.
const FUNC: &[u8] = b"package p; func _() {";

/// What a source is when it is not a whole file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// Declarations, parsed after [`PACKAGE`].
    Decls,
    /// Statements, parsed in [`FUNC`].
    Stmts,
}

/// Go's `format.Source`: `src` in gofmt's standard form. `src` is a
/// file, a list of declarations or a list of statements. A part of a
/// file keeps the white space around it and the indentation of its
/// first line.
///
/// # Errors
///
/// The syntax errors of `src`, or [`FormatError::TooDeep`].
pub fn source(src: &[u8]) -> Result<Vec<u8>, FormatError> {
    let whole = parse_file(src, ParseMode::PARSE_COMMENTS);
    if whole.errors.is_empty() {
        let source = Source {
            src,
            tree: &whole.tree,
            lines: &whole.lines,
        };
        let sorted = Sorted::of(src, &whole.tree, &whole.lines);
        return Ok(print(Config::GOFMT, source, Root::File(sorted.as_ref()))?);
    }
    if !first_says(&whole, "expected 'package'") {
        return Err(syntax(src, &whole));
    }
    let text = [PACKAGE, src].concat();
    let decls = parse_file(&text, ParseMode::PARSE_COMMENTS);
    if decls.errors.is_empty() {
        return Ok(part(src, &text, &decls, Part::Decls)?);
    }
    if !first_says(&decls, "expected declaration") {
        return Err(syntax(&text, &decls));
    }
    let text = [FUNC, src, b"\n\n}"].concat();
    let stmts = parse_file(&text, ParseMode::PARSE_COMMENTS);
    if stmts.errors.is_empty() {
        return Ok(part(src, &text, &stmts, Part::Stmts)?);
    }
    Err(syntax(&text, &stmts))
}

/// The error of `parsed`, the parse of `text` under no file name, with
/// Go's text for it: the first error, at its place after `//line`
/// directives, and how many follow.
fn syntax(text: &[u8], parsed: &Parsed) -> FormatError {
    let Some((first, more)) = parsed.errors.split_first() else {
        return FormatError::Syntax("no errors".to_owned());
    };
    let at = adjusted_error(text, &parsed.lines, &parsed.directives, first);
    // A directive's file name is cleaned, and joined to the directory
    // of a file without a name, which leaves it as it is.
    let mut place = at
        .file
        .map_or_else(String::new, |name| gopath::clean(&lossy(name.text(text))));
    if at.line > 0 {
        if !place.is_empty() {
            place.push(':');
        }
        place = if at.column == 0 {
            format!("{place}{}", at.line)
        } else {
            format!("{place}{}:{}", at.line, at.column)
        };
    }
    let mut shown = if place.is_empty() {
        first.message.clone()
    } else {
        format!("{place}: {}", first.message)
    };
    if !more.is_empty() {
        shown = format!("{shown} (and {} more errors)", more.len());
    }
    FormatError::Syntax(shown)
}

/// Whether the error that Go's `scanner.ErrorList.Error` shows, the
/// first, has `text` in its message.
fn first_says(parsed: &Parsed, text: &str) -> bool {
    parsed
        .errors
        .first()
        .is_some_and(|error| error.message.contains(text))
}

/// Whether Go's `format` package takes `byte` for white space.
const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

/// Go's `format` for a part of a file: `src`, which is `parsed` when it
/// is wrapped as `text`.
fn part(src: &[u8], text: &[u8], parsed: &Parsed, part: Part) -> Result<Vec<u8>, TooDeep> {
    // The white space that `src` starts with, up to its last line break,
    // stays. What follows it is the indentation of the first line.
    let space = src.iter().take_while(|&&byte| is_space(byte)).count();
    let leading = src.get(..space).unwrap_or_default();
    let kept = leading
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |at| at + 1);
    let last_line = leading.get(kept..).unwrap_or_default();
    // Blanks count only where there is no tab, and then as one tab.
    let tabs: usize = last_line
        .iter()
        .map(|&byte| usize::from(byte == b'\t'))
        .sum();
    let indent = if tabs == 0 && last_line.contains(&b' ') {
        1
    } else {
        tabs
    };
    let config = Config {
        // The statements are a level deeper than they are to be.
        indent: indent.cast_signed() - isize::from(part == Part::Stmts),
        ..Config::GOFMT
    };
    let source = Source {
        src: text,
        tree: &parsed.tree,
        lines: &parsed.lines,
    };
    let printed = print_file(config, source)?;
    let out = unwrap(&printed, config.indent, part);
    if out.is_empty() {
        // Nothing but white space.
        return Ok(src.to_vec());
    }
    let trailing = src.iter().rev().take_while(|&&byte| is_space(byte)).count();
    let mut result = Vec::with_capacity(kept + indent + out.len() + trailing);
    result.extend_from_slice(leading.get(..kept).unwrap_or_default());
    result.resize(kept + indent, b'\t');
    result.extend_from_slice(out);
    result.extend_from_slice(src.get(src.len() - trailing..).unwrap_or_default());
    Ok(result)
}

/// Go's `sourceAdj`: `printed` without what was put around the part and
/// without the white space around that. gofmt has put the package clause
/// on a line of its own, and the function after an empty line.
fn unwrap(printed: &[u8], indent: isize, part: Part) -> &[u8] {
    let indent = usize::try_from(indent).unwrap_or(0);
    let inner = match part {
        Part::Decls => printed.get(indent + "package p\n".len()..),
        Part::Stmts => printed
            .get(2 * indent + "package p\n\nfunc _() {".len()..)
            .and_then(|rest| rest.get(..rest.len().checked_sub("}\n".len())?)),
    };
    // Go cuts at these places without a check. They are always there.
    trim_space(inner.unwrap_or_default())
}
