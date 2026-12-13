//! The text of a paragraph or a heading as Markdown. Go's `mdPrinter`
//! with the printer gopls sets up: see `DocCommentToMarkdown` there.

use gounicode::trim_space;

use super::text::doc_link_parts;
use super::{Doc, Text};

/// Appends `text` to `out` as plain text of Markdown: a backslash before
/// each character that Markdown reads as markup, and a space for each
/// newline, so that no line of the text starts a block. Go's `escape`.
fn escape(out: &mut Vec<u8>, text: &[u8]) {
    for &byte in text {
        match byte {
            b'\n' => out.push(b' '),
            b'`' | b'_' | b'*' | b'[' | b'<' | b'\\' => out.extend_from_slice(&[b'\\', byte]),
            _ => out.push(byte),
        }
    }
}

/// Appends the URL of the doc link with `text` in its brackets, as
/// gopls's `DocLinkURL` makes it and Go's printer writes it: no
/// parenthesis in it ends the link.
fn doc_link_url(out: &mut Vec<u8>, link_target: &[u8], text: &[u8]) {
    let [package, recv, name] = doc_link_parts(text);
    let dot: &[u8] = if recv.is_empty() { b"" } else { b"." };
    let hash: &[u8] = if name.is_empty() { b"" } else { b"#" };
    let parts = [
        b"https://",
        link_target,
        b"/",
        package,
        hash,
        recv,
        dot,
        name,
    ];
    for &byte in parts.iter().copied().flatten() {
        match byte {
            b'(' => out.extend_from_slice(b"%28"),
            b')' => out.extend_from_slice(b"%29"),
            _ => out.push(byte),
        }
    }
}

/// Where the escape goes in a line that would start a list or a heading
/// in Markdown: before a first `+`, `-`, `*` or `#`, and before the `.`
/// or `)` after a number at the start.
fn escape_at(line: &[u8]) -> Option<usize> {
    let digits = line.iter().take_while(|byte| byte.is_ascii_digit()).count();
    match line.get(digits) {
        Some(b'+' | b'-' | b'*' | b'#') if digits == 0 => Some(0),
        Some(b'.' | b')') if digits > 0 => Some(digits),
        _ => None,
    }
}

/// The writer of the texts of a comment as Markdown.
pub struct Links<'doc> {
    doc: &'doc Doc,
    /// The host and path before the package of a doc link.
    target: &'doc [u8],
    /// The text in work, before it is trimmed.
    raw: Vec<u8>,
}

impl<'doc> Links<'doc> {
    pub const fn to(doc: &'doc Doc, target: &'doc [u8]) -> Self {
        Self {
            doc,
            target,
            raw: Vec::new(),
        }
    }

    /// Appends the pieces of a paragraph or a heading to `out` as one
    /// line without the white space around it. Go's `text`.
    pub fn line(&mut self, out: &mut Vec<u8>, texts: &[Text]) {
        self.raw.clear();
        for &text in texts {
            self.piece(text);
        }
        let line = trim_space(&self.raw);
        let (before, after) = line
            .split_at_checked(escape_at(line).unwrap_or(0))
            .unwrap_or((b"", line));
        out.extend_from_slice(before);
        if escape_at(line).is_some() {
            out.push(b'\\');
        }
        out.extend_from_slice(after);
    }

    /// Appends a piece to the text in work. Go's `rawText`.
    fn piece(&mut self, text: Text) {
        let bytes = &self.doc.bytes;
        let span = match text {
            Text::Plain(span) => return escape(&mut self.raw, span.of(bytes)),
            Text::Url(span) | Text::Link(span, _) | Text::DocLink(span) => span,
        };
        self.raw.push(b'[');
        escape(&mut self.raw, span.of(bytes));
        self.raw.extend_from_slice(b"](");
        match text {
            Text::Link(_, link) => {
                let link = usize::try_from(link)
                    .ok()
                    .and_then(|at| self.doc.links.get(at));
                self.raw
                    .extend_from_slice(link.map_or(&[][..], |link| link.url.of(bytes)));
            }
            Text::DocLink(_) => doc_link_url(&mut self.raw, self.target, span.of(bytes)),
            Text::Plain(_) | Text::Url(_) => self.raw.extend_from_slice(span.of(bytes)),
        }
        self.raw.push(b')');
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;

    /// gopls's `linkTarget` setting is any text, and Go's printer keeps a
    /// parenthesis of the URL from ending the link. The recorded answers
    /// have one target, without parentheses.
    #[test]
    fn a_parenthesis_in_the_target_does_not_end_a_doc_link() {
        let markdown = parse(b"See [os.File].").markdown(b"h/(x)");
        assert_eq!(
            String::from_utf8_lossy(&markdown),
            "See [os.File](https://h/%28x%29/os#File).\n"
        );
    }
}
