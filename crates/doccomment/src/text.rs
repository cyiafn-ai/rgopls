//! The text of a paragraph cut into plain text and links. Go's
//! `parseLinkedText` and `parseText`.

use gounicode::{decode_first, decode_last, is_punct};

use super::stdpkgs::is_std_pkg;
use super::url::{auto_url, ident, is_name, valid_import_path};
use super::{Doc, Span, Text, index};

/// What `text` is before its last `.Name` and that name, if it ends in
/// an exported name. Go's `splitDocName`.
fn split_name(text: &[u8]) -> Option<[&[u8]; 2]> {
    let dot = text.iter().rposition(|&byte| byte == b'.');
    let (before, name) = match dot {
        Some(dot) => (text.get(..dot)?, text.get(dot + 1..)?),
        None => (&[][..], text),
    };
    is_name(name).then_some([before, name])
}

/// The package, the receiver and the name that the text of a doc link
/// names, the last two empty where it names none. Go's `docLink`.
pub fn doc_link_parts(inner: &[u8]) -> [&[u8]; 3] {
    let text = inner.strip_prefix(b"*").unwrap_or(inner);
    let Some([before, name]) = split_name(text) else {
        return [text, b"", b""];
    };
    match split_name(before) {
        Some([package, recv]) => [package, recv, name],
        None => [before, b"", name],
    }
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
    let [package, _, _] = doc_link_parts(inner);
    if package.contains(&b'/') {
        return valid_import_path(package);
    }
    is_std_pkg(package)
}

/// Appends `text` to `out` with ` `` ` as a left and `''` as a right
/// double quote, Go's `parseText`. Three or more backticks stay.
///
/// With `urls`, nothing changes inside a URL, a URL does not start
/// inside an identifier, and where each URL starts and ends in `out` is
/// added to `urls`.
fn convert(out: &mut Vec<u8>, text: &[u8], mut urls: Option<&mut Vec<Span>>) {
    let mut wrote = 0;
    let mut at = 0;
    while let Some(rest) = text.get(at..)
        && !rest.is_empty()
    {
        if let Some(urls) = &mut urls
            && let Some(url) = auto_url(rest)
        {
            out.extend_from_slice(text.get(wrote..at).unwrap_or_default());
            let start = out.len();
            at += url;
            wrote = at;
            out.extend_from_slice(rest.get(..url).unwrap_or_default());
            urls.push(Span::from(start, out));
            continue;
        }
        let word = if urls.is_some() { ident(rest) } else { 0 };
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

/// What a pair of brackets links to.
#[derive(Clone, Copy)]
enum Target {
    /// A link definition, by its index in the comment.
    Defined(u32),
    /// A package or a symbol of one.
    Doc,
}

/// Cuts the paragraphs of a comment into pieces, once every link
/// definition of the comment is in `doc`.
pub struct Linker<'doc> {
    doc: &'doc mut Doc,
    /// The URLs of the plain text in work.
    urls: Vec<Span>,
}

impl<'doc> Linker<'doc> {
    pub const fn new(doc: &'doc mut Doc) -> Self {
        Self {
            doc,
            urls: Vec::new(),
        }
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
        self.plain(text.get(wrote..));
        let paragraph = Span::from(start, &self.doc.texts);
        self.doc.paragraphs.push(paragraph);
    }

    /// Adds what is in the brackets as a link, and the text from `wrote`
    /// to the brackets before it, if it is a link. Returns the place up
    /// to which `text` is now cut.
    fn link(&mut self, text: &[u8], wrote: usize, brackets: Brackets) -> usize {
        let Some(target) = self.target(text, brackets) else {
            return wrote;
        };
        self.plain(text.get(wrote..brackets.open));
        let inner = text.get(brackets.open + 1..brackets.close);
        let start = self.doc.bytes.len();
        convert(&mut self.doc.bytes, inner.unwrap_or_default(), None);
        let span = Span::from(start, &self.doc.bytes);
        self.doc.texts.push(match target {
            Target::Defined(link) => Text::Link(span, link),
            Target::Doc => Text::DocLink(span),
        });
        brackets.close + 1
    }

    /// What the text in the brackets links to, if it is a link. A link
    /// definition that it uses is marked as used.
    ///
    /// A definition is looked up as Go does, by the text since the first
    /// of several opening brackets, without those brackets and with a
    /// space for each tab and newline. The link is the text after the
    /// last of them all the same.
    fn target(&mut self, text: &[u8], brackets: Brackets) -> Option<Target> {
        let part = |range| text.get(range).unwrap_or_default();
        let since_first = part(brackets.first + 1..brackets.close).iter();
        let key = since_first.filter(|&&byte| byte != b'[').map(|&byte| {
            let space = matches!(byte, b'\n' | b'\t');
            if space { b' ' } else { byte }
        });
        let Doc { links, bytes, .. } = &mut *self.doc;
        let mut defined = links.iter_mut().enumerate();
        if let Some((at, link)) =
            defined.find(|(_, link)| key.clone().eq(link.text.of(bytes).iter().copied()))
        {
            link.used = true;
            return Some(Target::Defined(index(at)));
        }
        let inner = part(brackets.open + 1..brackets.close);
        let before = part(0..brackets.open);
        let after = part(brackets.close + 1..text.len());
        is_doc_link(inner, before, after).then_some(Target::Doc)
    }

    /// Adds plain text: a piece for each URL in it and for the text
    /// around them.
    fn plain(&mut self, text: Option<&[u8]>) {
        let Doc { bytes, texts, .. } = &mut *self.doc;
        let mut start = index(bytes.len());
        self.urls.clear();
        convert(bytes, text.unwrap_or_default(), Some(&mut self.urls));
        for &url in &self.urls {
            texts.push(Text::Plain(Span {
                start,
                end: url.start,
            }));
            texts.push(Text::Url(url));
            start = url.end;
        }
        texts.push(Text::Plain(Span::from(
            usize::try_from(start).unwrap_or(usize::MAX),
            bytes,
        )));
    }
}
