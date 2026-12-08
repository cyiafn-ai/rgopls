//! Comments: scanning them, the line directives they can carry, and the
//! carriage returns `go/scanner` strips from their text.

use std::borrow::Cow;

use super::classes;
use super::cursor::{Cursor, position};

/// What follows `//` or `/*` in a comment that is a line directive.
const DIRECTIVE_PREFIX: &[u8] = b"line ";
/// The length of `//line ` and of `/*line `.
const DIRECTIVE_START: usize = 7;
/// The largest line or column number a directive may give. `go/scanner` and
/// the Go compiler share this limit.
const MAX_LINE_OR_COLUMN: u64 = 1 << 30;

/// A byte range of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// The offset of the first byte.
    pub start: u32,
    /// The offset just after the last byte.
    pub end: u32,
}

impl Span {
    /// The bytes of `src` in the range, or nothing if `src` is too short.
    #[must_use]
    pub fn text(self, src: &[u8]) -> &[u8] {
        let range = usize::try_from(self.start)
            .ok()
            .zip(usize::try_from(self.end).ok());
        range
            .and_then(|(start, end)| src.get(start..end))
            .unwrap_or_default()
    }
}

/// A `//line file:line:column` or `/*line file:line:column*/` directive,
/// which says that the source after it came from somewhere else.
///
/// The scanner records directives and never applies them: every position it
/// reports is a real offset in the scanned source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineDirective {
    /// The offset at which the directive takes effect: just after the
    /// comment, and for a `//line` comment just after its newline.
    pub offset: u32,
    /// The file name, as written and neither cleaned nor made absolute. It is
    /// `None` when the name in force is the scanned file's own.
    pub file: Option<Span>,
    /// The line number given for `offset`, from 1.
    pub line: u32,
    /// The column number given for `offset`, from 1, or 0 when the directive
    /// gives none.
    pub column: u32,
}

/// What scanning one comment found.
pub struct Comment {
    /// The offset of the first newline inside a `/* */` comment.
    pub newline: Option<u32>,
    /// The line directive the comment is, if it is a valid one.
    pub directive: Option<LineDirective>,
}

/// Scans the comment that starts at `start`. Its first `/` is consumed and
/// the current character is the `/` or `*` after it. `file` is the file name
/// in force, which a directive without one keeps.
pub fn scan(cursor: &mut Cursor<'_>, start: usize, file: Option<Span>) -> Comment {
    let block = cursor.ch() == Some('*');
    cursor.next();
    let mut newline = None;
    let terminated = if block {
        block_body(cursor, &mut newline)
    } else {
        while !matches!(cursor.ch(), None | Some('\n')) {
            cursor.skip_while(classes::LINE_COMMENT);
        }
        true
    };
    if !terminated {
        cursor.error(start, "comment not terminated");
    }
    // A directive must be a whole comment and, as a `//` comment, start its
    // line. It takes effect after the comment, newline included.
    let after = cursor.offset() + usize::from(!block && cursor.ch().is_some());
    let directive = (terminated && (block || cursor.at_line_start(start)))
        .then(|| directive(cursor, start, after, file))
        .flatten();
    Comment { newline, directive }
}

/// Scans a `/* */` comment after its opening and reports whether it is
/// terminated. `newline` receives the offset of the first newline.
fn block_body(cursor: &mut Cursor<'_>, newline: &mut Option<u32>) -> bool {
    loop {
        match cursor.ch() {
            None => return false,
            Some('*') => {
                cursor.next();
                if cursor.ch() == Some('/') {
                    cursor.next();
                    return true;
                }
            }
            Some('\n') => {
                newline.get_or_insert(position(cursor.offset()));
                cursor.next();
            }
            Some(_) => cursor.skip_while(classes::BLOCK_COMMENT),
        }
    }
}

/// The text after the last colon of a directive, which should be a number.
struct Field<'text> {
    /// The index just after the colon.
    index: usize,
    /// The text after the colon.
    digits: &'text [u8],
}

impl Field<'_> {
    /// The number, if the text is one: decimal digits that fit in 64 bits.
    fn number(&self) -> Option<u64> {
        let digits = str::from_utf8(self.digits).ok()?;
        let unsigned = digits.bytes().all(|byte| byte.is_ascii_digit());
        digits.parse().ok().filter(|_| unsigned)
    }

    /// The number, if it can be a line or a column.
    fn line_or_column(&self) -> Option<u32> {
        let number = self.number()?;
        let in_range = (1..=MAX_LINE_OR_COLUMN).contains(&number);
        u32::try_from(number).ok().filter(|_| in_range)
    }
}

/// Splits `text` at its last colon. The colon is searched from the right
/// because a Windows file name can hold one.
fn last_field(text: &[u8]) -> Option<Field<'_>> {
    let index = text.iter().rposition(|&byte| byte == b':')? + 1;
    let digits = text.get(index..).unwrap_or_default();
    Some(Field { index, digits })
}

/// What follows `//line ` or `/*line ` in `comment`, if it starts that way.
fn directive_text(comment: &[u8]) -> Option<&[u8]> {
    // The carriage return of a line that ends in "\r\n" is not part of a
    // `//line` directive, as in the Go compiler.
    let ([b'/', b'*', inner @ .., b'*', b'/']
    | [b'/', b'/', inner @ .., b'\r']
    | [b'/', b'/', inner @ ..]) = comment
    else {
        return None;
    };
    inner.strip_prefix(DIRECTIVE_PREFIX)
}

/// `bytes` as text, with U+FFFD in place of each byte that is not UTF-8.
/// Go's JSON encoder does the same to the message gopls sends.
fn replace_invalid(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        text.push_str(chunk.valid());
        let replacements = chunk.invalid().iter().map(|_| char::REPLACEMENT_CHARACTER);
        text.extend(replacements);
    }
    text
}

/// Reads the comment from `start` up to the current character as a line
/// directive that takes effect at `after`, or reports why it is an invalid
/// one. A comment that is no directive is `None` without an error.
fn directive(
    cursor: &mut Cursor<'_>,
    start: usize,
    after: usize,
    file: Option<Span>,
) -> Option<LineDirective> {
    let text = directive_text(cursor.text_from(start))?;
    let base = start + DIRECTIVE_START;
    let report = |cursor: &mut Cursor<'_>, what: &str, field: &Field<'_>| {
        let digits = replace_invalid(field.digits);
        cursor.error(
            base + field.index,
            format!("invalid {what} number: {digits}"),
        );
        None
    };
    let last = last_field(text)?;
    if last.number().is_none() {
        return report(cursor, "line", &last);
    }
    // The form is file:line:column if a number comes before the last one,
    // and file:line otherwise.
    let before = text.get(..last.index - 1).unwrap_or_default();
    let (line, column) = match last_field(before).filter(|field| field.number().is_some()) {
        Some(line) => (line, Some(last)),
        None => (last, None),
    };
    let column_number = match &column {
        Some(field) => match field.line_or_column() {
            Some(number) => number,
            None => return report(cursor, "column", field),
        },
        None => 0,
    };
    let Some(line_number) = line.line_or_column() else {
        return report(cursor, "line", &line);
    };
    let written = Span {
        start: position(base),
        end: position(base + line.index - 1),
    };
    // A column without a file name keeps the name in force.
    let keeps_name = column.is_some() && line.index == 1;
    // A directive at the very end of the source describes no position, and
    // `go/token` does not record it either.
    (after < cursor.source().len()).then_some(LineDirective {
        offset: position(after),
        file: if keeps_name { file } else { Some(written) },
        line: line_number,
        column: column_number,
    })
}

/// `text` without the carriage returns that `go/scanner` removes from the
/// text of a comment or a raw string literal.
///
/// A lexeme spans the source as it is, so this gives the text upstream's
/// scanner would return. In a `/* */` comment a carriage return between `*`
/// and `/` stays, because removing it would close the comment early.
#[must_use]
pub fn strip_carriage_returns(text: &[u8]) -> Cow<'_, [u8]> {
    if !text.contains(&b'\r') {
        return Cow::Borrowed(text);
    }
    let block_comment = text.starts_with(b"/*");
    let mut stripped = Vec::with_capacity(text.len());
    for (index, &byte) in text.iter().enumerate() {
        let closes_comment = block_comment
            && stripped.len() > 2
            && stripped.last() == Some(&b'*')
            && text.get(index + 1) == Some(&b'/');
        if byte != b'\r' || closes_comment {
            stripped.push(byte);
        }
    }
    Cow::Owned(stripped)
}
