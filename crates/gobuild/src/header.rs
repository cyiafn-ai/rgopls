//! The build constraints at the top of a file.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use buildconstraint::ParseError;
use gounicode::trim_space;

use super::context::Context;
use super::read::ReadFault;

/// Why a file cannot be judged for a build. It prints as Go's error does,
/// after the name of the file.
#[derive(Debug)]
pub enum Unmatched {
    /// The file cannot be opened or read.
    Open(io::Error),
    /// Its start is not that of a source file.
    Read(ReadFault),
    /// It has two `//go:build` lines.
    MultipleGoBuild,
    /// Its `//go:build` line is wrong.
    GoBuild(ParseError),
}

impl Display for Unmatched {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(error) => error.fmt(f),
            Self::Read(fault) => fault.fmt(f),
            Self::MultipleGoBuild => f.write_str("multiple //go:build comments"),
            Self::GoBuild(invalid) => write!(f, "parsing //go:build line: {invalid}"),
        }
    }
}

impl Error for Unmatched {}

/// The top of a file: its leading comments, as far as build constraints
/// may be in them.
struct Top<'a> {
    /// The lines up to the last blank line before the first line that is
    /// not a `//` comment. Old `// +build` lines count only here.
    lines: &'a [u8],
    /// The `//go:build` line, which may also come after that.
    go_build: Option<&'a [u8]>,
}

/// What is left of a line after the comments it starts with.
enum Rest {
    /// Nothing: the line is comments, or the start of one that goes on.
    Comment,
    /// Something that is not a comment, which ends the top of the file.
    Code,
}

/// Reads the comments that `line` starts with. `in_block` says whether a
/// `/*` comment is open, before and after.
fn skip_comments(mut line: &[u8], in_block: &mut bool) -> Rest {
    while !line.is_empty() {
        if *in_block {
            let Some(end) = line.windows(2).position(|pair| pair == b"*/") else {
                return Rest::Comment;
            };
            *in_block = false;
            line = trim_space(line.get(end + 2..).unwrap_or_default());
        } else if line.starts_with(b"//") {
            return Rest::Comment;
        } else if let Some(rest) = line.strip_prefix(b"/*") {
            *in_block = true;
            line = trim_space(rest);
        } else {
            return Rest::Code;
        }
    }
    Rest::Comment
}

/// Whether `line`, trimmed, is a `//go:build` line. Unlike
/// [`buildconstraint::is_go_build`] it takes one that ends in a carriage
/// return or other space.
fn is_go_build_comment(line: &[u8]) -> bool {
    let Some(rest) = line.strip_prefix(b"//go:build") else {
        return false;
    };
    rest.is_empty() || trim_space(rest).len() < rest.len()
}

/// Finds the top of `content`: Go's `parseFileHeader`.
fn top(content: &[u8]) -> Result<Top<'_>, Unmatched> {
    let mut top = Top {
        lines: b"",
        go_build: None,
    };
    // Whether a line that is not blank and no `//` comment was seen.
    let mut ended = false;
    let mut in_block = false;
    let mut rest = content;
    while !rest.is_empty() {
        let line_end = rest.iter().position(|&byte| byte == b'\n');
        let (line, after) = line_end.map_or((rest, &[][..]), |end| {
            (
                rest.get(..end).unwrap_or_default(),
                rest.get(end + 1..).unwrap_or_default(),
            )
        });
        rest = after;
        let line = trim_space(line);
        if line.is_empty() && !ended {
            top.lines = content
                .get(..content.len() - rest.len())
                .unwrap_or_default();
            continue;
        }
        ended |= !line.starts_with(b"//");
        if !in_block && is_go_build_comment(line) {
            if top.go_build.is_some() {
                return Err(Unmatched::MultipleGoBuild);
            }
            top.go_build = Some(line);
        }
        if matches!(skip_comments(line, &mut in_block), Rest::Code) {
            break;
        }
    }
    Ok(top)
}

/// Whether the constraints at the top of `source` hold for `context`:
/// Go's `shouldBuild`.
///
/// A `//go:build` line decides alone. Without one, every `// +build` line
/// in the leading comments that are followed by a blank line must hold.
///
/// # Errors
///
/// When there are two `//go:build` lines or the one there is, is wrong.
/// A wrong `// +build` line is passed over.
pub fn should_build(context: &Context, source: &[u8]) -> Result<bool, Unmatched> {
    let top = top(source)?;
    if let Some(line) = top.go_build {
        let x = buildconstraint::parse(line).map_err(Unmatched::GoBuild)?;
        return Ok(context.eval(&x));
    }
    let mut matches = true;
    for line in top.lines.split(|&byte| byte == b'\n') {
        let line = trim_space(line);
        // Go evaluates every line, although the first that fails decides.
        if buildconstraint::is_plus_build(line)
            && let Ok(x) = buildconstraint::parse(line)
        {
            matches &= context.eval(&x);
        }
    }
    Ok(matches)
}
