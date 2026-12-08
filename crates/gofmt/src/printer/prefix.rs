//! One comment: the white space before it, its text, and what follows.

use buildconstraint::{is_go_build, is_plus_build};
use gosyntax::ast::Pos;
use gosyntax::token::Token;
use gounicode::trim_space_end;

use super::comments::Flushed;
use super::output::{nlimit, write_byte, write_string};
use super::space::{Space, write_whitespace};
use super::strip::strip_common_prefix;
use super::{Position, Printer, is_line};

/// The comment that was written last.
#[derive(Clone, Copy, Debug)]
pub struct Last {
    pub slash: Pos,
    /// Whether it is a `//` comment.
    pub line: bool,
}

impl Last {
    pub fn of(slash: Pos, text: &[u8]) -> Self {
        let line = is_line(text);
        Self { slash, line }
    }
}

/// Go's `writeCommentPrefix`: writes the white space before a comment at
/// `pos`, with as much of the pending white space as places the comment
/// well. `next` is the position of the token `tok` after all comments,
/// `prev` the comment before this one in its group.
pub fn write_comment_prefix(
    p: &mut Printer<'_>,
    pos: Position,
    next: Position,
    prev: Option<Last>,
    tok: Token,
) {
    if p.output.is_empty() {
        // Nothing is before the first thing printed.
        return;
    }
    if pos.line == p.last.line && prev.is_none_or(|prev| !prev.line) {
        same_line(p, pos.line == next.line, prev);
    } else {
        let aligned = tok != Token::Rbrace && pos.column == next.column;
        let dropped = drop_to_linebreak(p, aligned) && prev.is_none();
        other_line(p, pos, dropped, prev);
    }
}

/// The comment is on the line of the last thing printed: one separator
/// at least goes between them.
fn same_line(p: &mut Printer<'_>, joins_next: bool, prev: Option<Last>) {
    let mut separated = false;
    // Only the first comment of a group takes pending white space.
    if prev.is_none() {
        let mut count = 0;
        for at in 0..p.pending.len() {
            match p.pending.get(at) {
                Space::Blank => p.pending.set(at, Space::Ignore),
                // A tab that is there stays: commented struct fields
                // line up by it.
                Space::Vtab => separated = true,
                Space::Indent => {}
                Space::Ignore | Space::Newline | Space::Formfeed | Space::Unindent => {
                    count = at;
                    break;
                }
            }
        }
        write_whitespace(p, count);
    }
    if !separated {
        // A `/* */` comment with the next token on its line gets a
        // blank, any other a tab.
        write_byte(p, if joins_next { b' ' } else { b'\t' }, 1);
    }
}

/// Drops the pending horizontal space up to the first line break and
/// writes what is before it. `aligned` says that the comment lines up
/// with the next token, which is not a closing brace. Returns whether a
/// line break was dropped.
fn drop_to_linebreak(p: &mut Printer<'_>, aligned: bool) -> bool {
    let mut dropped = false;
    let mut count = 0;
    for at in 0..p.pending.len() {
        let piece = p.pending.get(at);
        if matches!(piece, Space::Blank | Space::Vtab) {
            p.pending.set(at, Space::Ignore);
            continue;
        }
        // An unindent that is not the last belongs to what was printed,
        // a list of several lines for one. The last one closes a block,
        // unless the comment lines up with the next token: then it is a
        // comment for the next case of a switch.
        let applies = p.pending.get(at + 1) == Space::Unindent || aligned;
        if piece == Space::Indent || piece == Space::Unindent && applies {
            continue;
        }
        if piece.is_linebreak() {
            p.pending.set(at, Space::Ignore);
            dropped = true;
        }
        count = at;
        break;
    }
    write_whitespace(p, count);
    dropped
}

/// The comment is on another line than the last thing printed: one line
/// break at least goes between them.
fn other_line(p: &mut Printer<'_>, pos: Position, dropped: bool, prev: Option<Last>) {
    let mut count = if pos.is_valid() && p.last.is_valid() {
        pos.line.saturating_sub(p.last.line)
    } else {
        0
    };
    // Outside any block, a blank line before a doc comment stays.
    if p.indent == 0 && dropped {
        count += 1;
    }
    if count == 0 && prev.is_some_and(|prev| prev.line) {
        count = 1;
    }
    if count > 0 {
        // Formfeeds, so that the comment does not line up with the
        // lines before it.
        write_byte(p, 0x0c, nlimit(count));
    }
}

/// Go's `writeComment`: writes a comment with the text `text` that is at
/// `slash` in the source.
pub fn write_comment(p: &mut Printer<'_>, slash: Pos, text: &[u8]) {
    let pos = p.pos_for(slash);
    let indent = p.indent;
    if text.starts_with(b"//line ") && (!pos.is_valid() || pos.column == 1) {
        // A line directive is one only in the first column.
        p.indent = 0;
    }
    if is_line(text) {
        if is_go_build(text) {
            p.go_build.push(p.output.len());
        } else if is_plus_build(text) {
            p.plus_build.push(p.output.len());
        }
        write_string(p, pos, trim_space_end(text), true);
    } else {
        write_block_comment(p, pos, text);
    }
    p.indent = indent;
}

/// Writes a `/* */` comment line by line, so that each line gets the
/// indentation of the printer.
fn write_block_comment(p: &mut Printer<'_>, pos: Position, text: &[u8]) {
    let mut pos = pos;
    // A comment that starts in the first column and is indented now gets
    // the look of one that was indented before: its common prefix is
    // then the same however often it is formatted.
    let shift = pos.is_valid() && pos.column == 1 && p.indent > 0;
    let mut shifted = Vec::new();
    let mut lines: Vec<&[u8]> = text.split(|&byte| byte == b'\n').collect();
    if shift {
        for (at, line) in lines.iter().enumerate() {
            shifted.extend_from_slice(if at == 0 { b"" } else { b"\n   " });
            shifted.extend_from_slice(line);
        }
        lines = shifted.split(|&byte| byte == b'\n').collect();
    }
    strip_common_prefix(&mut lines);
    for (at, line) in lines.iter().enumerate() {
        if at > 0 {
            write_byte(p, 0x0c, 1);
            pos = p.pos;
        }
        if !line.is_empty() {
            write_string(p, pos, trim_space_end(line), true);
        }
    }
}

/// Go's `writeCommentSuffix`: writes the pending white space after a
/// comment, with one line break when `needs_linebreak` says so, and no
/// other.
pub fn write_comment_suffix(p: &mut Printer<'_>, needs_linebreak: bool) -> Flushed {
    let mut needs_linebreak = needs_linebreak;
    let mut flushed = Flushed::default();
    for at in 0..p.pending.len() {
        let piece = p.pending.get(at);
        if matches!(piece, Space::Blank | Space::Vtab) {
            p.pending.set(at, Space::Ignore);
        } else if piece.is_linebreak() && needs_linebreak {
            needs_linebreak = false;
            flushed.wrote_newline = true;
        } else if piece.is_linebreak() {
            flushed.dropped_ff |= piece == Space::Formfeed;
            p.pending.set(at, Space::Ignore);
        }
    }
    write_whitespace(p, p.pending.len());
    if needs_linebreak {
        write_byte(p, b'\n', 1);
        flushed.wrote_newline = true;
    }
    flushed
}
