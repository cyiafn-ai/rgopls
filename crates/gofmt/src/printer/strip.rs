//! The common prefix of the lines of a `/* */` comment, which the printer
//! takes off before it indents each line itself.

/// Go's `isBlank`: whether `line` is white space only.
fn is_blank(line: &[u8]) -> bool {
    line.iter().all(|&byte| byte <= b' ')
}

/// Go's `commonPrefix`: the white space and stars that `a` and `b` both
/// start with.
fn common_prefix<'text>(a: &'text [u8], b: &[u8]) -> &'text [u8] {
    let same = a
        .iter()
        .zip(b)
        .take_while(|&(&x, &y)| x == y && (x <= b' ' || x == b'*'));
    a.get(..same.count()).unwrap_or_default()
}

/// The prefix that the lines between the first and the last have in
/// common, and blank ones made empty. `None` when there is no line with
/// text between them.
fn inner_prefix<'text>(lines: &mut [&'text [u8]]) -> Option<&'text [u8]> {
    let count = lines.len();
    let inner = lines
        .get_mut(1..count.saturating_sub(1))
        .unwrap_or_default();
    let mut prefix: Option<&[u8]> = None;
    for line in inner {
        if is_blank(line) {
            *line = b"";
        } else {
            prefix = Some(common_prefix(prefix.unwrap_or(line), line));
        }
    }
    prefix
}

/// The prefix without what stands for the comment text's own indentation
/// after the `/*` of the first line `first`, when no line of stars is
/// there.
fn without_text_indent<'text>(prefix: &'text [u8], first: &[u8]) -> &'text [u8] {
    let after = first.get(2..).unwrap_or_default();
    if is_blank(after) {
        // No text on the first line: up to three blanks or one tab keep
        // the text indented against the `/*` and `*/`.
        let blanks = prefix
            .iter()
            .rev()
            .take(3)
            .take_while(|&&byte| byte == b' ');
        let mut end = prefix.len() - blanks.count();
        if end == prefix.len() && prefix.last() == Some(&b'\t') {
            end -= 1;
        }
        return prefix.get(..end).unwrap_or_default();
    }
    // Text on the first line: the white space before it, with two blanks
    // for the `/*` unless a tab follows the `/*` directly.
    let space = after.iter().take_while(|&&byte| byte <= b' ').count();
    let white = after.get(..space).unwrap_or_default();
    let rest = if white.first() == Some(&b'\t') {
        prefix.strip_suffix(white)
    } else {
        prefix
            .strip_suffix(white)
            .and_then(|rest| rest.strip_suffix(b"  "))
    };
    rest.unwrap_or(prefix)
}

/// Go's `stripCommonPrefix`: takes a common prefix off every line of a
/// `/* */` comment but the first, by rules of thumb that keep a comment
/// whose text is indented, or has a line of stars at the left, looking
/// the same after the printer indents each line.
pub fn strip_common_prefix(lines: &mut [&[u8]]) {
    let (Some(&first), Some(&last)) = (lines.first(), lines.last()) else {
        return;
    };
    if lines.len() <= 1 {
        return;
    }
    // Without a line with text in between, the last line gives the
    // prefix.
    let mut prefix = inner_prefix(lines).unwrap_or_else(|| common_prefix(last, last));
    let star = prefix.iter().position(|&byte| byte == b'*');
    if let Some(star) = star {
        // A line of stars: one blank before it goes, so that the stars
        // stay under the one of the `/*`.
        let before = prefix.get(..star).unwrap_or_default();
        prefix = before.strip_suffix(b" ").unwrap_or(before);
    } else {
        prefix = without_text_indent(prefix, first);
    }
    let closing = last.windows(2).position(|pair| pair == b"*/");
    let before = last
        .get(..closing.unwrap_or(last.len()))
        .unwrap_or_default();
    let alone = is_blank(before);
    if !alone {
        // More text on the last line: it lines up like the others.
        prefix = common_prefix(prefix, last);
    }
    for line in lines.iter_mut().skip(1) {
        *line = line.get(prefix.len()..).unwrap_or_default();
    }
    if let Some(end) = lines.last_mut().filter(|_| alone) {
        // A closing `*/` alone on its line goes under the `/*`.
        *end = if star.is_some() { b" */" } else { b"*/" };
    }
}
