//! The lines of a comment cut into spans: paragraphs, headings, code
//! blocks and lists. Go's `parseSpans`.

use super::lines::{indented, is_heading, is_list, is_old_heading};

/// What a span of lines is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Code,
    Heading,
    List,
    OldHeading,
    Para,
}

/// Lines `start..end` of a comment, and what they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

struct Cutter<'lines, 'text> {
    lines: &'lines [&'text [u8]],
    /// List items before this line belong to a list although they are
    /// not indented: an indented line follows them at once, so the writer
    /// forgot to indent the items.
    bare_list_end: usize,
}

/// The spans of `lines`, which [`unindent`](super::lines::unindent)
/// returned. No span holds an empty line at its start or end.
pub fn spans(lines: &[&[u8]]) -> Vec<Span> {
    let mut cutter = Cutter {
        lines,
        bare_list_end: 0,
    };
    let mut spans = Vec::new();
    let mut at = 0;
    loop {
        at += cutter.rest(at).take_while(|line| line.is_empty()).count();
        if at >= lines.len() {
            return spans;
        }
        // Lines without indentation that are no paragraph are the start
        // of a list or of code that the writer forgot to indent.
        let plain = if indented(cutter.line(at)) {
            None
        } else {
            cutter.unindented(at)
        };
        let span = plain.unwrap_or_else(|| cutter.indented(at));
        at = span.end;
        spans.push(span);
    }
}

impl<'text> Cutter<'_, 'text> {
    fn line(&self, at: usize) -> &'text [u8] {
        self.lines.get(at).copied().unwrap_or_default()
    }

    /// The lines from `at` on.
    fn rest(&self, at: usize) -> impl Iterator<Item = &'text [u8]> {
        self.lines.get(at..).unwrap_or_default().iter().copied()
    }

    /// The span of indented lines that starts at `start`: a list or a
    /// code block. It ends before the next line that is not indented.
    /// Blank lines are part of it, but not at its end.
    fn indented(&self, start: usize) -> Span {
        // A list that was not indented takes more such items up to the
        // first blank line.
        let mut bare_items = start < self.bare_list_end;
        let mut at = start + 1;
        while at < self.lines.len() {
            let line = self.line(at);
            let inside = line.is_empty() || indented(line) || (bare_items && is_list(line));
            if !inside {
                break;
            }
            bare_items &= !line.is_empty();
            at += 1;
        }
        let blank = self.lines.get(start..at).unwrap_or_default().iter().rev();
        let mut end = at - blank.take_while(|line| line.is_empty()).count();
        // A closing brace that was not indented belongs to the code.
        if self.line(end).starts_with(b"}") {
            end += 1;
        }
        let kind = if is_list(self.line(start)) {
            Kind::List
        } else {
            Kind::Code
        };
        Span { start, end, kind }
    }

    /// The span of lines without indentation that starts at `start`: a
    /// paragraph or a heading. It ends at the next blank or indented line.
    ///
    /// When an indented line follows at once, the last lines may be what
    /// that line continues: list items, or a line of code that ends in
    /// `{` or `\`. They are left to the next span, and `None` says that
    /// nothing else is left for this one.
    fn unindented(&mut self, start: usize) -> Option<Span> {
        let more = self.rest(start + 1);
        let stop = start
            + 1
            + more
                .take_while(|line| !line.is_empty() && !indented(line))
                .count();
        let mut end = stop;
        let next = self.line(stop);
        if !next.is_empty() && !is_list(next) {
            let last = self.line(stop - 1);
            if is_list(last) {
                self.bare_list_end = stop;
                let before = self
                    .lines
                    .get(start..stop - 1)
                    .unwrap_or_default()
                    .iter()
                    .rev();
                end = stop - 1 - before.take_while(|line| is_list(line)).count();
            } else if last.ends_with(b"{") || last.ends_with(b"\\") {
                end = stop - 1;
            }
            if start == end {
                return None;
            }
        }
        let alone = end - start == 1;
        let kind = if alone && is_heading(self.line(start)) {
            Kind::Heading
        } else if alone && is_old_heading(self.lines, start) {
            Kind::OldHeading
        } else {
            Kind::Para
        };
        Some(Span { start, end, kind })
    }
}
