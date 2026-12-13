//! Go's `go/doc/comment` at Go 1.27, as far as gofmt and gopls use it:
//! [`parse()`] reads the text of a doc comment as `Parser.Parse` does,
//! [`Doc::comment`] writes it in the standard form, as `Printer.Comment`
//! does, and [`Doc::markdown`] as Markdown, as `Printer.Markdown` does.
//! [`synopsis()`] is the first sentence of a comment, Go's
//! `doc.Synopsis`.
//!
//! The text is a comment without its markers, a `\n` after each line.
//! A doc comment has paragraphs, headings (`# Title`), code blocks
//! (indented lines), lists (indented lines that start with `-` or `1.`),
//! links (`[text]`, with a `[text]: url` line elsewhere) and doc links
//! (`[os.File]`).
//!
//! ```
//! let doc = doccomment::parse(b"A list:\n * one\n * two\n");
//! assert_eq!(doc.comment(), b"A list:\n  - one\n  - two\n");
//! ```

mod lines;
mod markdown;
mod parse;
mod print;
mod spans;
mod stdpkgs;
mod synopsis;
mod text;
mod url;

#[cfg(test)]
mod tests;

pub use parse::parse;
pub use synopsis::synopsis;

/// A range of a vector of a [`Doc`], or of the bytes it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    start: u32,
    end: u32,
}

/// A length or an index as a [`Span`] holds it. A doc comment is far
/// shorter than the 4 GiB at which this stops counting.
fn index(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

impl Span {
    /// The range from `start` to the end of `all`.
    fn from<T>(start: usize, all: &[T]) -> Self {
        Self {
            start: index(start),
            end: index(all.len()),
        }
    }

    /// The part of `all` that the range covers.
    fn of<T>(self, all: &[T]) -> &[T] {
        let start = usize::try_from(self.start).unwrap_or(usize::MAX);
        let end = usize::try_from(self.end).unwrap_or(usize::MAX);
        all.get(start..end).unwrap_or_default()
    }
}

/// A parsed doc comment, Go's `comment.Doc`.
///
/// Everything in it is a range of one of its vectors: a comment costs a
/// handful of allocations however many paragraphs and links it has.
#[derive(Debug, Default)]
pub struct Doc {
    /// The text of every heading, code block, piece of a paragraph and
    /// link definition.
    bytes: Vec<u8>,
    /// The pieces of every paragraph.
    texts: Vec<Text>,
    /// Each paragraph as a range of `texts`, those of list items too.
    paragraphs: Vec<Span>,
    /// The items of every list.
    items: Vec<Item>,
    blocks: Vec<Block>,
    /// The link definitions, in the order of the comment.
    links: Vec<LinkDef>,
}

impl Doc {
    /// The comment in gofmt's standard form, without comment markers, as
    /// `Printer.Comment` writes it: a blank line between blocks, code
    /// indented by a tab, list items as ` - ` or ` 1. `, and the link
    /// definitions last, those that a link uses before the others.
    #[must_use]
    pub fn comment(&self) -> Vec<u8> {
        print::comment(self)
    }

    /// The comment as Markdown, as `Printer.Markdown` writes it for
    /// gopls: headings at the third level without an id, and a doc link
    /// to `https://<link_target>/<package>#<symbol>`.
    #[must_use]
    pub fn markdown(&self, link_target: &[u8]) -> Vec<u8> {
        print::markdown(self, link_target)
    }
}

/// A block of a comment.
#[derive(Clone, Copy, Debug)]
enum Block {
    /// A heading, with its text in `bytes`.
    Heading(Span),
    /// A paragraph, by its index in `paragraphs`.
    Paragraph(u32),
    /// A code block: its lines in `bytes`, a `\n` after each.
    Code(Span),
    List(List),
}

/// A list. Its two flags are Go's `BlankBefore` and `BlankBetween`.
#[derive(Clone, Copy, Debug)]
struct List {
    /// The range of `items`.
    items: Span,
    /// Whether a blank line goes before the list.
    blank_before: bool,
    /// Whether a blank line goes between its items.
    blank_between: bool,
}

/// An item of a list.
#[derive(Clone, Copy, Debug)]
struct Item {
    /// The number as written, in `bytes`. Empty for a bullet.
    number: Span,
    /// The range of `paragraphs`.
    paragraphs: Span,
}

/// A piece of a paragraph, with its text in `bytes`.
#[derive(Clone, Copy, Debug)]
enum Text {
    Plain(Span),
    /// A URL in plain text, which links to itself.
    Url(Span),
    /// The text of a link, which was in brackets, and the index of its
    /// definition in `links`.
    Link(Span, u32),
    /// The text of a doc link, which was in brackets.
    DocLink(Span),
}

/// A link definition, `[text]: url`.
#[derive(Clone, Copy, Debug)]
struct LinkDef {
    text: Span,
    url: Span,
    /// Whether a link of the comment uses it.
    used: bool,
}
