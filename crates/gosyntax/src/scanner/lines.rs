//! Line and column of a byte offset, from the scanner's line-start table,
//! and the position `go/token` reports for it after line directives.

use super::comment::{LineDirective, Span};

/// A position as the line it is on and how far into the line it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineColumn {
    /// The line, from 0.
    pub line: u32,
    /// The number of bytes between the start of the line and the position.
    pub column: u32,
}

/// The line and column of `offset`, where `lines` holds the offset of each
/// line start in increasing order, as [`super::Scanner::lines`] gives them.
///
/// It is a binary search, because every position the server reports goes
/// through it. An offset before the first line start is on line 0.
#[must_use]
pub fn line_column(lines: &[u32], offset: u32) -> LineColumn {
    let line = lines
        .partition_point(|&start| start <= offset)
        .saturating_sub(1);
    let start = lines.get(line).copied().unwrap_or(0);
    LineColumn {
        line: u32::try_from(line).unwrap_or(u32::MAX),
        column: offset.saturating_sub(start),
    }
}

/// A position after the line directives are applied: what `go/token`'s
/// `File.PositionFor(pos, true)` reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Adjusted {
    /// The file name the directive in force gives, as written. It is `None`
    /// for the scanned file's own name.
    pub file: Option<Span>,
    /// The line, from 1.
    pub line: u32,
    /// The column in bytes, from 1, or 0 where a directive without a column
    /// is in force.
    pub column: u32,
}

/// The position of `offset` after `directives` are applied, where `lines`
/// and `directives` are the scanner's tables for the source.
#[must_use]
pub fn adjusted(lines: &[u32], directives: &[LineDirective], offset: u32) -> Adjusted {
    let at = line_column(lines, offset);
    let before = directives.partition_point(|directive| directive.offset <= offset);
    let in_force = before.checked_sub(1).and_then(|last| directives.get(last));
    let Some(directive) = in_force else {
        return Adjusted {
            file: None,
            line: at.line + 1,
            column: at.column + 1,
        };
    };
    let distance = at.line - line_column(lines, directive.offset).line;
    let column = if directive.column == 0 {
        0
    } else if distance == 0 {
        directive.column + (offset - directive.offset)
    } else {
        at.column + 1
    };
    Adjusted {
        file: directive.file,
        line: directive.line + distance,
        column,
    }
}

#[cfg(test)]
mod tests {
    use super::{LineColumn, line_column};

    #[test]
    fn offsets_map_to_the_line_that_holds_them() {
        // The line starts of "ab\n\ncd\n".
        let lines = [0, 3, 4];
        let cases = [
            (0, (0, 0)),
            (1, (0, 1)),
            (2, (0, 2)),
            (3, (1, 0)),
            (4, (2, 0)),
            (5, (2, 1)),
            (7, (2, 3)),
            (1000, (2, 996)),
        ];
        for (offset, (line, column)) in cases {
            let want = LineColumn { line, column };
            assert_eq!(line_column(&lines, offset), want, "offset {offset}");
        }
    }

    #[test]
    fn a_table_without_lines_puts_every_offset_on_line_zero() {
        let want = LineColumn { line: 0, column: 9 };
        assert_eq!(line_column(&[], 9), want, "empty table");
    }
}
