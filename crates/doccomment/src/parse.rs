//! The parser of a doc comment. Go's `Parser.Parse`.

use gounicode::trim_space;

use super::lines::{Marker, link_def, list_marker, unindent};
use super::spans::{Kind, spans};
use super::text::Linker;
use super::{Block, Doc, Item, LinkDef, List, Span, index};

/// Parses the text of a doc comment, as `Parser.Parse` of a zero
/// `Parser` does.
///
/// `text` is the comment without its markers: for a `/* */` comment what
/// is between them, for `//` lines what follows each `//`, without one
/// leading space, and a `\n` after each line. It need not be UTF-8.
#[must_use]
pub fn parse(text: &[u8]) -> Doc {
    let split: Vec<&[u8]> = text.split(|&byte| byte == b'\n').collect();
    let lines = unindent(&split);
    let mut builder = Builder::default();
    let mut before = 0;
    for span in spans(&lines) {
        let part = lines.get(span.start..span.end).unwrap_or_default();
        builder.block(span.kind, part, before < span.start);
        before = span.end;
    }
    builder.finish()
}

/// The first pass over a comment: every block, with the text of each
/// paragraph set aside until the link definitions are all known.
#[derive(Default)]
struct Builder {
    doc: Doc,
    /// The text of every paragraph.
    raw: Vec<u8>,
    /// Each paragraph as a range of `raw`.
    paragraphs: Vec<Span>,
}

impl Builder {
    /// Adds the block of `kind` that `lines` are. `after_blank` says that
    /// a blank line is before it.
    fn block(&mut self, kind: Kind, lines: &[&[u8]], after_blank: bool) {
        let first = lines.first().copied().unwrap_or_default();
        let block = match kind {
            Kind::List => Block::List(self.list(lines, after_blank)),
            Kind::Code => Block::Code(self.code(lines)),
            Kind::OldHeading => Block::Heading(self.keep(trim_space(first))),
            Kind::Heading => {
                let title = first.get(1..).unwrap_or_default();
                Block::Heading(self.keep(trim_space(title)))
            }
            Kind::Para => {
                let Some(paragraph) = self.paragraph(lines) else {
                    return;
                };
                Block::Paragraph(paragraph)
            }
        };
        self.doc.blocks.push(block);
    }

    /// Stores `bytes` in the comment.
    fn keep(&mut self, bytes: &[u8]) -> Span {
        let start = self.doc.bytes.len();
        self.doc.bytes.extend_from_slice(bytes);
        Span::from(start, &self.doc.bytes)
    }

    fn code(&mut self, lines: &[&[u8]]) -> Span {
        let start = self.doc.bytes.len();
        for line in unindent(lines) {
            self.doc.bytes.extend_from_slice(line);
            self.doc.bytes.push(b'\n');
        }
        Span::from(start, &self.doc.bytes)
    }

    /// Sets aside the paragraph that `lines` are and returns its index.
    /// If every line is a link definition, they are added to the comment
    /// and there is no paragraph. There is none without lines either.
    fn paragraph(&mut self, lines: &[&[u8]]) -> Option<u32> {
        if lines.iter().all(|line| link_def(line).is_some()) {
            for [text, url] in lines.iter().filter_map(|line| link_def(line)) {
                let link = LinkDef {
                    text: self.keep(text),
                    url: self.keep(url),
                    used: false,
                };
                self.doc.links.push(link);
            }
            return None;
        }
        let start = self.raw.len();
        for (at, line) in lines.iter().enumerate() {
            if at > 0 {
                self.raw.push(b'\n');
            }
            self.raw.extend_from_slice(line);
        }
        self.paragraphs.push(Span::from(start, &self.raw));
        Some(index(self.paragraphs.len() - 1))
    }

    /// Ends the paragraph of a list item that `lines` are.
    fn end_paragraph(&mut self, lines: &mut Vec<&[u8]>) {
        if self.paragraph(lines).is_some()
            && let Some(item) = self.doc.items.last_mut()
        {
            item.paragraphs.end = index(self.paragraphs.len());
        }
        lines.clear();
    }

    /// Starts an item of a list at a line with `marker`.
    fn item(&mut self, marker: &Marker<'_>) {
        let item = Item {
            number: self.keep(marker.number),
            paragraphs: Span::from(self.paragraphs.len(), &self.paragraphs),
        };
        self.doc.items.push(item);
    }

    /// Adds the items of the list that `lines` are, Go's `list`. A line
    /// starts an item if it has a marker of the kind of the first line,
    /// bullet or number. A blank line ends a paragraph of an item.
    fn list(&mut self, lines: &[&[u8]], after_blank: bool) -> List {
        let first_marker = lines.first().and_then(|line| list_marker(line));
        let numbered = first_marker.is_some_and(|marker| !marker.number.is_empty());
        let first = self.doc.items.len();
        let mut blank_between = false;
        let mut paragraph = Vec::new();
        for &line in lines {
            let marker = list_marker(line).filter(|marker| marker.number.is_empty() != numbered);
            if let Some(marker) = &marker {
                self.end_paragraph(&mut paragraph);
                self.item(marker);
            }
            let text = trim_space(marker.map_or(line, |marker| marker.rest));
            if text.is_empty() {
                blank_between = true;
                self.end_paragraph(&mut paragraph);
            } else {
                paragraph.push(text);
            }
        }
        self.end_paragraph(&mut paragraph);
        let items = Span::from(first, &self.doc.items);
        let one = |item: &Item| item.paragraphs.end - item.paragraphs.start == 1;
        blank_between |= !items.of(&self.doc.items).iter().all(one);
        List {
            items,
            blank_before: after_blank || blank_between,
            blank_between,
        }
    }

    /// The second pass: the text of each paragraph cut into plain text
    /// and links.
    fn finish(mut self) -> Doc {
        self.doc.paragraphs.reserve_exact(self.paragraphs.len());
        let mut linker = Linker::new(&mut self.doc);
        for paragraph in &self.paragraphs {
            linker.paragraph(paragraph.of(&self.raw));
        }
        self.doc
    }
}
