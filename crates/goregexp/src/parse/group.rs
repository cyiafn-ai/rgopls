//! Groups: `(`, `)`, and everything that starts with `(?`.

use super::tree::Tree;
use super::{Flags, Frame, Parser};
use crate::fault::{Code, SyntaxError};

/// Reads a `(` and what belongs to it.
pub fn open(parser: &mut Parser<'_>) -> Result<(), SyntaxError> {
    let rest = parser.cursor.rest();
    if !rest.starts_with("(?") {
        parser.cursor.pos += 1;
        open_capture(parser, "");
        return Ok(());
    }
    // Go asks for at least one character after the name's `<`.
    let python = rest.len() > 4 && rest.starts_with("(?P<");
    let dotnet = rest.len() > 3 && rest.starts_with("(?<");
    if python || dotnet {
        return named(parser, rest, if python { 4 } else { 3 });
    }
    flag_group(parser)
}

/// Opens a capturing group. The empty name is no name.
fn open_capture(parser: &mut Parser<'_>, name: &str) {
    let index = u32::try_from(parser.names.len()).unwrap_or(u32::MAX);
    parser.names.push(name.to_owned());
    open_frame(parser, Some(index));
}

fn open_frame(parser: &mut Parser<'_>, capture: Option<u32>) {
    let frame = Frame::new(capture, parser.flags);
    parser
        .outer
        .push(std::mem::replace(&mut parser.frame, frame));
}

/// Reads `(?P<name>` or `(?<name>`. `rest` starts at the `(` and the name
/// starts `prefix` bytes in.
fn named(parser: &mut Parser<'_>, rest: &str, prefix: usize) -> Result<(), SyntaxError> {
    let Some(end) = rest.find('>') else {
        return Err(SyntaxError::new(Code::InvalidNamedCapture, rest));
    };
    let name = rest.get(prefix..end).unwrap_or_default();
    let word = |byte: u8| byte == b'_' || byte.is_ascii_alphanumeric();
    let start = parser.cursor.pos;
    parser.cursor.pos += end + 1;
    if name.is_empty() || !name.bytes().all(word) {
        return Err(parser.cursor.fail(Code::InvalidNamedCapture, start));
    }
    open_capture(parser, name);
    Ok(())
}

/// What a character means inside `(?...)`.
enum Flag {
    /// A letter that switches a flag.
    Bit(u8),
    /// The `-` after which letters switch flags off.
    Minus,
    /// The `:` that opens a group or the `)` that ends the flags.
    End,
    /// Anything else, which Go does not support.
    Unknown,
}

const fn flag(ch: char) -> Flag {
    match ch {
        'i' => Flag::Bit(Flags::FOLD),
        'm' => Flag::Bit(Flags::MULTI_LINE),
        's' => Flag::Bit(Flags::DOT_NEWLINE),
        'U' => Flag::Bit(Flags::LAZY),
        '-' => Flag::Minus,
        ':' | ')' => Flag::End,
        _ => Flag::Unknown,
    }
}

/// Reads `(?flags)`, which changes the flags for the rest of the enclosing
/// group, or `(?flags:`, which opens a group that does not capture. The
/// flags may be empty.
fn flag_group(parser: &mut Parser<'_>) -> Result<(), SyntaxError> {
    let start = parser.cursor.pos;
    parser.cursor.pos += 2;
    let mut flags = parser.flags;
    let mut clearing = false;
    let mut saw_flag = false;
    while let Some(ch) = parser.cursor.bump() {
        match flag(ch) {
            Flag::Bit(bit) => {
                flags = Flags(if clearing {
                    flags.0 & !bit
                } else {
                    flags.0 | bit
                });
                saw_flag = true;
            }
            Flag::Minus if !clearing => {
                clearing = true;
                saw_flag = false;
            }
            Flag::End if !clearing || saw_flag => {
                if ch == ':' {
                    open_frame(parser, None);
                }
                parser.flags = flags;
                return Ok(());
            }
            Flag::Minus | Flag::End | Flag::Unknown => break,
        }
    }
    Err(parser.cursor.fail(Code::InvalidPerlOp, start))
}

/// Reads a `)`: closes the innermost group and adds it to the group around
/// it.
pub fn close(parser: &mut Parser<'_>) -> Result<(), SyntaxError> {
    let Some(parent) = parser.outer.pop() else {
        return Err(SyntaxError::new(
            Code::UnexpectedParen,
            parser.cursor.pattern,
        ));
    };
    parser.cursor.pos += 1;
    let frame = std::mem::replace(&mut parser.frame, parent);
    parser.flags = frame.flags;
    let capture = frame.capture;
    let tree = parser.collapse(frame)?;
    let tree = match capture {
        Some(index) => Tree::capture(index, tree),
        None => tree,
    };
    parser.push(tree)
}
