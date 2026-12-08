//! A parsed comment written in gofmt's standard form. Go's
//! `Printer.Comment`.

use super::{Block, Doc, List, Span, Text};

/// What a continuation line of a list item starts with.
const ITEM_INDENT: &[u8] = b"    ";

struct Printer<'doc> {
    doc: &'doc Doc,
    out: Vec<u8>,
}

pub fn comment(doc: &Doc) -> Vec<u8> {
    let mut printer = Printer {
        doc,
        out: Vec::with_capacity(doc.bytes.len() + doc.bytes.len() / 8),
    };
    for (at, &block) in doc.blocks.iter().enumerate() {
        let tight = matches!(block, Block::List(list) if !list.blank_before);
        if at > 0 && !tight {
            printer.out.push(b'\n');
        }
        printer.block(block);
    }
    // The definitions that a link uses, then the others: to drop the
    // unused ones, delete the last block.
    for used in [true, false] {
        let mut links = doc.links.iter().filter(|link| link.used == used).peekable();
        if links.peek().is_some() {
            printer.out.push(b'\n');
        }
        for link in links {
            printer.out.push(b'[');
            printer.bytes(link.text);
            printer.out.extend_from_slice(b"]: ");
            printer.bytes(link.url);
            printer.out.push(b'\n');
        }
    }
    printer.out
}

impl Printer<'_> {
    fn bytes(&mut self, span: Span) {
        self.out.extend_from_slice(span.of(&self.doc.bytes));
    }

    fn block(&mut self, block: Block) {
        match block {
            Block::Paragraph(paragraph) => {
                self.paragraph(paragraph, b"");
                self.out.push(b'\n');
            }
            Block::Heading(text) => {
                self.out.extend_from_slice(b"# ");
                self.bytes(text);
                self.out.push(b'\n');
            }
            Block::Code(code) => self.code(code),
            Block::List(list) => self.list(list),
        }
    }

    /// Writes the lines of a code block, each after a tab unless it is
    /// empty.
    fn code(&mut self, code: Span) {
        let lines = code
            .of(&self.doc.bytes)
            .split_inclusive(|&byte| byte == b'\n');
        for line in lines {
            if line != b"\n" {
                self.out.push(b'\t');
            }
            self.out.extend_from_slice(line);
        }
    }

    fn list(&mut self, list: List) {
        let items = list.items.of(&self.doc.items);
        for (at, item) in items.iter().enumerate() {
            if at > 0 && list.blank_between {
                self.out.push(b'\n');
            }
            self.marker(item.number);
            self.item(item.paragraphs);
        }
    }

    /// Writes the marker of a list item: ` - ` or its number as ` 1. `.
    fn marker(&mut self, number: Span) {
        if number.start == number.end {
            self.out.extend_from_slice(b"  - ");
        } else {
            self.out.push(b' ');
            self.bytes(number);
            self.out.extend_from_slice(b". ");
        }
    }

    /// Writes the paragraphs of a list item, a blank line between two.
    fn item(&mut self, paragraphs: Span) {
        for paragraph in paragraphs.start..paragraphs.end {
            if paragraph > paragraphs.start {
                self.out.push(b'\n');
                self.out.extend_from_slice(ITEM_INDENT);
            }
            self.paragraph(paragraph, ITEM_INDENT);
            self.out.push(b'\n');
        }
    }

    /// Writes paragraph `at` of the comment, with `indent` after each
    /// newline in it.
    fn paragraph(&mut self, at: u32, indent: &[u8]) {
        let texts = usize::try_from(at)
            .ok()
            .and_then(|at| self.doc.paragraphs.get(at));
        for &text in texts.map_or(&[][..], |texts| texts.of(&self.doc.texts)) {
            let (open, span, close): (&[u8], _, &[u8]) = match text {
                Text::Plain(span) => (b"", span, b""),
                Text::Link(span) => (b"[", span, b"]"),
            };
            self.out.extend_from_slice(open);
            let mut lines = span.of(&self.doc.bytes).split(|&byte| byte == b'\n');
            self.out.extend_from_slice(lines.next().unwrap_or_default());
            for line in lines {
                self.out.push(b'\n');
                self.out.extend_from_slice(indent);
                self.out.extend_from_slice(line);
            }
            self.out.extend_from_slice(close);
        }
    }
}
