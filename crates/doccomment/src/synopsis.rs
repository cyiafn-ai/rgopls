//! The first sentence of a doc comment: Go's `doc.Synopsis`, which
//! gopls shows where an editor asks for a short hover.

use gounicode::{decode_first, fields, is_upper, trim_space};

use super::{Block, Doc, Text, parse};

/// What a text that Go takes for a notice and not for documentation
/// starts with, in lower case: Go's `IllegalPrefixes`.
const NOTICES: [&str; 3] = ["copyright", "all rights", "author"];

/// The first sentence of `text`, as Go's `firstSentence`: up to the
/// first period before white space that does not follow one capital
/// letter alone, and up to after the first ideographic period.
fn first_sentence(text: &[u8]) -> &[u8] {
    let [mut third, mut second, mut last] = ['\0'; 3];
    let mut at = 0;
    while let Some((ch, size)) = text.get(at..).and_then(decode_first) {
        let ch = if matches!(ch, '\n' | '\r' | '\t') {
            ' '
        } else {
            ch
        };
        let ends = ch == ' ' && last == '.' && (!is_upper(second) || is_upper(third));
        if ends || matches!(last, '。' | '．') {
            break;
        }
        (third, second, last) = (second, last, ch);
        at += size;
    }
    text.get(..at).unwrap_or(text)
}

/// Whether Go's `strings.ToLower` of `text` starts with `prefix`,
/// which is in lower case and ASCII. One character beyond ASCII has a
/// lower case in it: the dotted capital I.
fn lower_starts_with(text: &[u8], prefix: &str) -> bool {
    let mut rest = text;
    prefix.chars().all(|wanted| {
        let Some((ch, size)) = decode_first(rest) else {
            return false;
        };
        rest = rest.get(size..).unwrap_or_default();
        let lower = if ch == '\u{130}' {
            'i'
        } else {
            ch.to_ascii_lowercase()
        };
        // The stand-in for a byte that is not UTF-8 is never wanted.
        lower == wanted
    })
}

/// The first block of `doc`, if it is a paragraph, on one line as Go's
/// `Printer.Text` writes it without a width, with the link
/// definitions that the whole comment uses after a blank line.
fn first_paragraph(doc: &Doc) -> Option<Vec<u8>> {
    let Some(&Block::Paragraph(at)) = doc.blocks.first() else {
        return None;
    };
    let at = usize::try_from(at).ok()?;
    let texts = doc.paragraphs.get(at)?.of(&doc.texts);
    let mut long = Vec::new();
    for text in texts {
        let (Text::Plain(span) | Text::Url(span) | Text::Link(span, _) | Text::DocLink(span)) =
            *text;
        long.extend_from_slice(span.of(&doc.bytes));
    }
    let mut out = Vec::with_capacity(long.len() + 1);
    for (at, word) in fields(&long).enumerate() {
        if at > 0 {
            out.push(b' ');
        }
        out.extend_from_slice(word);
    }
    out.push(b'\n');
    let mut used = doc.links.iter().filter(|link| link.used).peekable();
    if used.peek().is_some() {
        out.push(b'\n');
    }
    for link in used {
        out.push(b'[');
        out.extend_from_slice(link.text.of(&doc.bytes));
        out.extend_from_slice(b"]: ");
        out.extend_from_slice(link.url.of(&doc.bytes));
        out.push(b'\n');
    }
    Some(out)
}

/// The first sentence of the doc comment `text` on one line, as Go's
/// `doc.Synopsis` gives it: nothing for a notice of copyright or
/// authors and for a comment that does not start with a paragraph.
#[must_use]
pub fn synopsis(text: &[u8]) -> Vec<u8> {
    let first = first_sentence(text);
    if NOTICES
        .iter()
        .any(|notice| lower_starts_with(first, notice))
    {
        return Vec::new();
    }
    let line = first_paragraph(&parse(first)).unwrap_or_default();
    trim_space(&line).to_vec()
}
