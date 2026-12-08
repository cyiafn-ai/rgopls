//! The text of a paragraph cut into plain text and links. Go's
//! `parseLinkedText` and `parseText`.

use gounicode::{decode_first, decode_last, is_punct};

use super::stdpkgs::is_std_pkg;
use super::url::{auto_url, ident, is_name, valid_import_path};
use super::{Doc, Span, Text};

/// What `text` is before its last `.Name`, if it ends in an exported
/// name. Go's `splitDocName`.
fn before_name(text: &[u8]) -> Option<&[u8]> {
    let dot = text.iter().rposition(|&byte| byte == b'.');
    let (before, name) = match dot {
        Some(dot) => (text.get(..dot)?, text.get(dot + 1..)?),
        None => (&[][..], text),
    };
    is_name(name).then_some(before)
}

/// Whether the text in brackets is a doc link, Go's `docLink` with a
/// parser that knows no package and no symbol but those of the standard
/// library: `pkg`, `pkg.Name` or `pkg.Recv.Name`, with a `*` before it or
/// not, where `pkg` is an import path with a slash or a package of the
/// standard library. `before` and `after` are the paragraph around the
/// brackets: punctuation or white space must be next to them.
fn is_doc_link(inner: &[u8], before: &[u8], after: &[u8]) -> bool {
    let apart = |next: Option<(char, usize)>| {
        next.is_none_or(|(ch, _)| is_punct(ch) || matches!(ch, ' ' | '\t' | '\n'))
    };
    if !apart(decode_last(before)) || !apart(decode_first(after)) {
        return false;
    }
    let name = inner.strip_prefix(b"*").unwrap_or(inner);
    let package = before_name(name).map_or(name, |package| before_name(package).unwrap_or(package));
    if package.contains(&b'/') {
        return valid_import_path(package);
    }
    is_std_pkg(package)
}

/// Appends `text` to `out` with ` `` ` as a left and `''` as a right
/// double quote, Go's `parseText`. Three or more backticks stay.
///
/// With `words`, nothing changes inside a URL, and a URL does not start
/// inside an identifier.
fn convert(out: &mut Vec<u8>, text: &[u8], words: bool) {
    let mut wrote = 0;
    let mut at = 0;
    while let Some(rest) = text.get(at..)
        && !rest.is_empty()
    {
        let word = if words {
            auto_url(rest).unwrap_or_else(|| ident(rest))
        } else {
            0
        };
        let quote = if word > 0 {
            at += word;
            continue;
        } else if rest.starts_with(b"```") {
            // Go counts the backticks after the third from the start of
            // `rest` again, so it skips them only if they are that far
            // on as well.
            at += 3;
            at += rest
                .iter()
                .skip(at)
                .take_while(|&&byte| byte == b'`')
                .count();
            continue;
        } else if rest.starts_with(b"``") {
            "\u{201c}"
        } else if rest.starts_with(b"''") {
            "\u{201d}"
        } else {
            at += 1;
            continue;
        };
        out.extend_from_slice(text.get(wrote..at).unwrap_or_default());
        out.extend_from_slice(quote.as_bytes());
        at += 2;
        wrote = at;
    }
    out.extend_from_slice(text.get(wrote..).unwrap_or_default());
}

/// A pair of brackets in the text of a paragraph, by the places of the
/// bytes.
#[derive(Clone, Copy)]
struct Brackets {
    /// The first `[` since the `]` before this pair.
    first: usize,
    /// The last `[` before `close`.
    open: usize,
    close: usize,
}

/// Cuts the paragraphs of a comment into pieces, once every link
/// definition of the comment is in `doc`.
pub struct Linker<'doc> {
    doc: &'doc mut Doc,
}

impl<'doc> Linker<'doc> {
    pub const fn new(doc: &'doc mut Doc) -> Self {
        Self { doc }
    }

    /// Adds a paragraph with the pieces of `text`, Go's
    /// `parseLinkedText`: `[text]` is a link if the comment defines
    /// `text` or if it is a doc link, and the rest is plain.
    pub fn paragraph(&mut self, text: &[u8]) {
        let start = self.doc.texts.len();
        let mut wrote = 0;
        // The first and the last `[` since the last `]`.
        let mut open: Option<[usize; 2]> = None;
        for (close, &byte) in text.iter().enumerate() {
            if byte == b'[' {
                open = Some([open.map_or(close, |[first, _]| first), close]);
            } else if byte == b']' {
                let brackets = open
                    .take()
                    .map(|[first, open]| Brackets { first, open, close });
                wrote = brackets.map_or(wrote, |brackets| self.link(text, wrote, brackets));
            }
        }
        self.piece(text.get(wrote..), true);
        let paragraph = Span::from(start, &self.doc.texts);
        self.doc.paragraphs.push(paragraph);
    }

    /// Adds what is in the brackets as a link, and the text from `wrote`
    /// to the brackets before it, if it is a link. Returns the place up
    /// to which `text` is now cut.
    fn link(&mut self, text: &[u8], wrote: usize, brackets: Brackets) -> usize {
        if !self.is_link(text, brackets) {
            return wrote;
        }
        self.piece(text.get(wrote..brackets.open), true);
        self.piece(text.get(brackets.open + 1..brackets.close), false);
        brackets.close + 1
    }

    /// Whether what is in the brackets is a link. A link definition that
    /// it uses is marked as used.
    ///
    /// A definition is looked up as Go does, by the text since the first
    /// of several opening brackets, without those brackets and with a
    /// space for each tab and newline. The link is the text after the
    /// last of them all the same.
    fn is_link(&mut self, text: &[u8], brackets: Brackets) -> bool {
        let part = |range| text.get(range).unwrap_or_default();
        let since_first = part(brackets.first + 1..brackets.close).iter();
        let key = since_first.filter(|&&byte| byte != b'[').map(|&byte| {
            let space = matches!(byte, b'\n' | b'\t');
            if space { b' ' } else { byte }
        });
        let Doc { links, bytes, .. } = &mut *self.doc;
        let mut defined = links.iter_mut();
        if let Some(link) = defined.find(|link| key.clone().eq(link.text.of(bytes).iter().copied()))
        {
            link.used = true;
            return true;
        }
        let inner = part(brackets.open + 1..brackets.close);
        is_doc_link(
            inner,
            part(0..brackets.open),
            part(brackets.close + 1..text.len()),
        )
    }

    /// Adds a piece: plain text if `plain`, else the text of a link.
    fn piece(&mut self, text: Option<&[u8]>, plain: bool) {
        let start = self.doc.bytes.len();
        convert(&mut self.doc.bytes, text.unwrap_or_default(), plain);
        let span = Span::from(start, &self.doc.bytes);
        let piece = if plain {
            Text::Plain(span)
        } else {
            Text::Link(span)
        };
        self.doc.texts.push(piece);
    }
}
