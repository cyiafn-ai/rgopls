//! What the printer appends to its output, and the positions it keeps
//! while it does.

use super::{Position, Printer};

/// Go's `nlimit`: at most [`MAX_NEWLINES`](super::MAX_NEWLINES).
pub const fn nlimit(count: usize) -> usize {
    if count > super::MAX_NEWLINES {
        super::MAX_NEWLINES
    } else {
        count
    }
}

/// Go's `writeIndent`.
fn write_indent(p: &mut Printer<'_>) {
    // Below zero for the first lines of a list of statements that
    // `format.Source` prints: Go then writes nothing and moves its
    // columns back all the same.
    let count = p.config.indent + p.indent.cast_signed();
    let tabs = usize::try_from(count).unwrap_or(0);
    p.output.resize(p.output.len() + tabs, b'\t');
    p.pos.offset += count;
    p.pos.column += count;
    p.out.column += count;
}

/// Go's `writeByte`: writes `byte` `count` times. A byte is white
/// space: a blank, a tab, a vertical tab, a newline or a formfeed.
pub fn write_byte(p: &mut Printer<'_>, byte: u8, count: usize) {
    let mut byte = byte;
    if p.end_alignment {
        // Ignore any alignment control character, and at the end of
        // the line, break with a formfeed to say that the alignment
        // ends.
        if matches!(byte, b'\t' | 0x0b) {
            byte = b' ';
        } else if matches!(byte, b'\n' | 0x0c) {
            byte = 0x0c;
            p.end_alignment = false;
        }
    }
    if p.out.column == 1 {
        // No white space is before the indentation.
        write_indent(p);
    }
    p.output.resize(p.output.len() + count, byte);
    p.pos.offset += count.cast_signed();
    if matches!(byte, b'\n' | 0x0c) {
        p.pos.line += count;
        p.out.line += count;
        p.pos.column = 1;
        p.out.column = 1;
        return;
    }
    p.pos.column += count.cast_signed();
    p.out.column += count.cast_signed();
}

/// Go's `writeString`: writes `text`, which is at `pos` in the
/// source. A literal goes between escapes, so that the tab writer
/// and the trimmer leave what is in it alone.
pub fn write_string(p: &mut Printer<'_>, pos: Position, text: &[u8], literal: bool) {
    if p.out.column == 1 {
        write_indent(p);
    }
    if pos.is_valid() {
        // The position of the text in the source is known: no need
        // to go by the one that the printer kept.
        p.pos = pos;
    }
    if literal {
        // Escapes protect the text from the tab writer. They can only
        // be bytes that no source has.
        p.output.push(tabwriter::ESCAPE);
    }
    p.output.extend_from_slice(text);
    let breaks = text.iter().filter(|&&byte| byte == b'\n' || byte == 0x0c);
    let lines = breaks.count();
    let length = text.len().cast_signed();
    p.pos.offset += length;
    if lines > 0 {
        // A raw string or a comment of several lines: alignment ends.
        p.end_alignment = true;
        let last = text.iter().rposition(|&byte| byte == b'\n' || byte == 0x0c);
        let column = length - last.unwrap_or(0).cast_signed();
        p.pos.line += lines;
        p.out.line += lines;
        p.pos.column = column;
        p.out.column = column;
    } else {
        p.pos.column += length;
        p.out.column += length;
    }
    if literal {
        p.output.push(tabwriter::ESCAPE);
    }
    p.last = p.pos;
}
