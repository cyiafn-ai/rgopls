//! What a line of a comment is: its indentation, and whether it is a
//! heading, a list item or a link definition.

use gounicode::{decode_first, decode_last, is_digit, is_letter, is_upper, trim_space};

use super::url::is_scheme;

/// Whether the line starts with a space or a tab.
pub const fn indented(line: &[u8]) -> bool {
    matches!(line.first(), Some(b' ' | b'\t'))
}

/// The spaces and tabs that the line starts with.
fn leading_space(line: &[u8]) -> &[u8] {
    let len = line
        .iter()
        .take_while(|&&byte| byte == b' ' || byte == b'\t')
        .count();
    line.get(..len).unwrap_or_default()
}

/// The lines without the indentation that they share and without the
/// empty lines at both ends, Go's `unindent`. A line of white space
/// alone comes back empty.
pub fn unindent<'text>(lines: &[&'text [u8]]) -> Vec<&'text [u8]> {
    let from = lines.iter().take_while(|line| line.is_empty()).count();
    let lines = lines.get(from..).unwrap_or_default();
    let mut prefix = leading_space(lines.first().copied().unwrap_or_default());
    for line in lines.iter().filter(|line| !line.is_empty()) {
        let same = prefix.iter().zip(line.iter()).take_while(|(a, b)| a == b);
        prefix = prefix.get(..same.count()).unwrap_or_default();
    }
    let cut = |line: &&'text [u8]| {
        let line = line.strip_prefix(prefix).unwrap_or(line);
        if trim_space(line).is_empty() {
            return &[][..];
        }
        line
    };
    let cut_lines = lines.iter().map(cut);
    let mut out: Vec<&[u8]> = cut_lines.skip_while(|line| line.is_empty()).collect();
    while out.pop_if(|line| line.is_empty()).is_some() {}
    out
}

/// Where `needle` starts in `text`.
pub fn find(text: &[u8], needle: &[u8]) -> Option<usize> {
    text.windows(needle.len()).position(|part| part == needle)
}

/// Whether the line is a heading of the new kind, `# Title`.
pub fn is_heading(line: &[u8]) -> bool {
    matches!(line, [b'#', b' ' | b'\t', ..]) && trim_space(line) != b"#"
}

/// The characters that a heading of the old kind cannot have. Go's list
/// also has the degree sign and the section sign, see [`is_old_heading`].
const NOT_IN_HEADING: &[u8] = b";:!?+*/=[]{}_^&~%#@<\">\\";

/// Whether what follows each `mark` in `line` is `allowed`.
fn each_followed<F>(line: &[u8], mark: u8, allowed: F) -> bool
where
    F: Fn(&[u8]) -> bool,
{
    let mut marks = line.iter().enumerate().filter(|&(_, &byte)| byte == mark);
    marks.all(|(at, _)| allowed(line.get(at + 1..).unwrap_or_default()))
}

/// Whether line `at` of `lines` is a heading of the old kind, Go's
/// `isOldHeading`: a line alone between blank lines, with text after it,
/// that starts with an upper case letter, ends in a letter or digit, and
/// has no punctuation but parentheses, commas, a `'s` and a period inside
/// a word.
pub fn is_old_heading(lines: &[&[u8]], at: usize) -> bool {
    let line = |index: usize| lines.get(index).copied();
    let before = at.checked_sub(1).and_then(line);
    let after = lines.get(at + 1..at + 3);
    let alone = before.is_some_and(<[u8]>::is_empty)
        && matches!(after, Some([blank, next]) if blank.is_empty() && !indented(next));
    if !alone {
        return false;
    }
    let text = trim_space(line(at).unwrap_or_default());
    let starts = decode_first(text).is_some_and(|(ch, _)| is_letter(ch) && is_upper(ch));
    let ends = decode_last(text).is_some_and(|(ch, _)| is_letter(ch) || is_digit(ch));
    let banned = text.iter().any(|byte| NOT_IN_HEADING.contains(byte))
        || find(text, "\u{b0}".as_bytes()).is_some()
        || find(text, "\u{a7}".as_bytes()).is_some();
    starts
        && ends
        && !banned
        && each_followed(text, b'\'', |rest| rest == b"s" || rest.starts_with(b"s "))
        && each_followed(text, b'.', |rest| !rest.starts_with(b" "))
}

/// The marker that a list item starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marker<'line> {
    /// The digits of a numbered item. Empty for a bullet.
    pub number: &'line [u8],
    /// The line after the marker.
    pub rest: &'line [u8],
}

/// The list marker at the start of the line after its indentation, Go's
/// `listMarker`: a bullet (`*`, `+`, `-` or U+2022) or digits before `.`
/// or `)`, and then white space and text.
pub fn list_marker(line: &[u8]) -> Option<Marker<'_>> {
    let line = trim_space(line);
    let (first, size) = decode_first(line)?;
    let (number, rest) = if matches!(first, '\u{2022}' | '*' | '+' | '-') {
        (&[][..], line.get(size..)?)
    } else {
        let digits = line.iter().take_while(|byte| byte.is_ascii_digit()).count();
        let (number, after) = line.split_at_checked(digits)?;
        let (&end, rest) = after.split_first()?;
        if digits == 0 || !matches!(end, b'.' | b')') {
            return None;
        }
        (number, rest)
    };
    indented(rest).then_some(Marker { number, rest })
}

/// Whether the line starts with a list marker after its indentation.
pub fn is_list(line: &[u8]) -> bool {
    list_marker(line).is_some()
}

/// The text and the URL of a link definition, `[text]: url`, Go's
/// `parseLink`. The URL must start with a scheme that Go knows and `://`.
pub fn link_def(line: &[u8]) -> Option<[&[u8]; 2]> {
    let inner = line.strip_prefix(b"[")?;
    let close = find(inner, b"]:")?;
    let (text, after) = inner.split_at_checked(close)?;
    let [_, _, b' ' | b'\t', target @ ..] = after else {
        return None;
    };
    let url = trim_space(target);
    let scheme = url.get(..find(url, b"://")?)?;
    is_scheme(scheme).then_some([text, url])
}
