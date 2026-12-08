//! A doc comment written in gofmt's standard form.

use gosyntax::ast::{Comment, is_directive};

/// Go's `allStars`: whether a star is the first thing after every line
/// break of a `/* */` comment and the blanks and tabs behind it, as in
/// comments of an old style.
fn all_stars(text: &[u8]) -> bool {
    let mut lines = text.split(|&byte| byte == b'\n').skip(1).peekable();
    while let Some(line) = lines.next() {
        let rest = line.iter().find(|&&byte| byte != b' ' && byte != b'\t');
        let star = match rest {
            Some(&byte) => byte == b'*',
            // A line break is next, or the end of the text.
            None => lines.peek().is_none(),
        };
        if !star {
            return false;
        }
    }
    true
}

/// A group of `//` comments taken apart.
struct Lines<'text> {
    /// The doc text: the comments without their slashes and one blank.
    text: Vec<u8>,
    /// The comments that are directives, such as `//go:generate`.
    directives: Vec<&'text [u8]>,
}

/// The doc text of a group of `//` comments, and its directives. `None`
/// when a `/* */` comment is among them.
fn line_text<'text>(texts: &'text [&[u8]]) -> Option<Lines<'text>> {
    let mut text = Vec::new();
    let mut directives = Vec::new();
    for &comment in texts {
        let after = comment.strip_prefix(b"//")?;
        if is_directive(after) {
            directives.push(comment);
            continue;
        }
        text.extend_from_slice(after.strip_prefix(b" ").unwrap_or(after));
        text.push(b'\n');
    }
    Some(Lines { text, directives })
}

/// The lines of a doc text as `//` comments, and the directives after
/// them.
fn line_comments(text: &[u8], directives: &[&[u8]]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let body = text.strip_suffix(b"\n").unwrap_or(text);
    let lines = body.split(|&byte| byte == b'\n');
    for line in lines.filter(|_| !text.is_empty()) {
        let bare = line.is_empty() || line.starts_with(b"\t");
        let marker: &[u8] = if bare { b"//" } else { b"// " };
        out.push([marker, line].concat());
    }
    if !directives.is_empty() {
        out.push(b"//".to_vec());
        out.extend(directives.iter().map(|directive| directive.to_vec()));
    }
    out
}

/// Go's `formatDocComment`: the comments of the group `list` with their
/// text in the standard form of `go/doc/comment`. `None` for a group
/// that stays as it is.
pub fn format_doc_comment(src: &[u8], list: &[Comment]) -> Option<Vec<Vec<u8>>> {
    let texts: Vec<_> = list.iter().map(|comment| comment.text(src)).collect();
    let texts: Vec<&[u8]> = texts.iter().map(AsRef::as_ref).collect();
    let first = texts.first()?;
    if let ([only], Some(inner)) = (texts.as_slice(), first.strip_prefix(b"/*")) {
        if !only.contains(&b'\n') || all_stars(only) {
            // A comment of one line or of an old style with stars is no
            // good doc comment. Formatting would make it worse.
            return None;
        }
        // Go cuts two bytes, which are the `*/` of a comment that ends.
        let inner = inner
            .get(..inner.len().saturating_sub(2))
            .unwrap_or_default();
        if inner.is_empty() {
            return None;
        }
        let text = doccomment::parse(inner).comment();
        return Some(vec![[&b"/*\n"[..], &text, b"*/"].concat()]);
    }
    let Lines { text, directives } = line_text(&texts)?;
    if text.is_empty() {
        return None;
    }
    let text = doccomment::parse(&text).comment();
    Some(line_comments(&text, &directives))
}
