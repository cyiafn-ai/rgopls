//! The text of a comment group without its comment markers: Go's
//! `CommentGroup.Text`.

use std::borrow::Cow;

use super::decls::CommentGroup;
use super::tree::Tree;

impl CommentGroup {
    /// The text of the comments, without their markers and without the
    /// directive lines among them: Go's `CommentGroup.Text`.
    ///
    /// `src` is the source the tree was parsed from. The text is bytes,
    /// because a comment need not be UTF-8.
    #[must_use]
    pub fn text(self, tree: &Tree, src: &[u8]) -> Vec<u8> {
        let comments: Vec<Cow<'_, [u8]>> = tree
            .list(self.list)
            .iter()
            .map(|comment| comment.text(src))
            .collect();
        group_text(comments.iter().map(AsRef::as_ref))
    }
}

/// The text of a group of comments, each given as the scanner has it,
/// with its `//` or `/*` and `*/`.
///
/// A line loses the space at its end, blank lines at the start are left
/// out, and a run of blank lines becomes one. A text that is not empty
/// ends in a newline.
pub fn group_text<'a, I>(comments: I) -> Vec<u8>
where
    I: IntoIterator<Item = &'a [u8]>,
{
    let mut text = Vec::new();
    let mut blank_pending = false;
    let lines = comments
        .into_iter()
        .filter_map(body)
        .flat_map(|body| body.split(|&byte| byte == b'\n'));
    for line in lines {
        let line = strip_trailing_whitespace(line);
        if line.is_empty() {
            blank_pending = !text.is_empty();
            continue;
        }
        if blank_pending {
            text.push(b'\n');
            blank_pending = false;
        }
        text.extend_from_slice(line);
        text.push(b'\n');
    }
    text
}

/// What one comment adds to the text of its group, or `None` for a `//`
/// directive, which adds nothing.
fn body(comment: &[u8]) -> Option<&[u8]> {
    if let Some(rest) = comment.strip_prefix(b"//") {
        // One space after the slashes is not part of the text. A line
        // without it may be a directive.
        if let Some(spaced) = rest.strip_prefix(b" ") {
            return Some(spaced);
        }
        return (rest.is_empty() || !is_directive(rest)).then_some(rest);
    }
    let end = comment.len().saturating_sub(2);
    Some(comment.get(2..end).unwrap_or_default())
}

/// Whether a `//` comment with the text `rest` after its slashes is a
/// directive, such as `//go:embed`, `//line` and `//export`: Go's
/// `isDirective`.
#[must_use]
pub fn is_directive(rest: &[u8]) -> bool {
    let named = [&b"line "[..], b"extern ", b"export "];
    named.iter().any(|prefix| rest.starts_with(prefix)) || tool_len(rest).is_some()
}

/// How long the tool of the directive `rest` is, where `rest` is a
/// comment after its slashes: the length of `go` in `go:embed`. A
/// directive is lower case letters and digits, a colon, and at least one
/// more of them.
pub fn tool_len(rest: &[u8]) -> Option<usize> {
    let lower_or_digit = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    let colon = rest.iter().position(|&byte| byte == b':')?;
    let tool = rest.get(..colon)?;
    let named = rest.get(colon + 1).is_some_and(lower_or_digit);
    (!tool.is_empty() && tool.iter().all(lower_or_digit) && named).then_some(colon)
}

/// `line` without the spaces, tabs, newlines and carriage returns at its
/// end: Go's `stripTrailingWhitespace`.
fn strip_trailing_whitespace(line: &[u8]) -> &[u8] {
    let kept = line
        .iter()
        .rposition(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
        .map_or(0, |last| last + 1);
    line.get(..kept).unwrap_or_default()
}
