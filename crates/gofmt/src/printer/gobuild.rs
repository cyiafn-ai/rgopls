//! Go's `fixGoBuildLines`: the `//go:build` and `// +build` lines of a
//! file brought together before the code, and made to say the same.
//!
//! It works on the output of the printer before the tab writer: every
//! comment is between [`ESCAPE`] bytes and a line ends in a line feed or
//! a formfeed.

use buildconstraint::Expr;
use tabwriter::ESCAPE;

use super::Printer;

const fn is_nl(byte: u8) -> bool {
    byte == b'\n' || byte == 0x0c
}

/// The offset after the last blank line that only `//` comments and
/// blank lines are before: the last place where build lines count.
fn last_place(output: &[u8]) -> usize {
    let mut insert = 0;
    let mut pos = 0;
    loop {
        let line = output.get(pos..).unwrap_or_default();
        let space = line
            .iter()
            .take_while(|&&byte| byte == b' ' || byte == b'\t');
        let text = line.get(space.count()..).unwrap_or_default();
        // Go asks for a fourth byte after the escape and the slashes.
        let comment = text.len() > 3 && text.starts_with(&[ESCAPE, b'/', b'/']);
        let length = if comment {
            text.iter()
                .position(|&byte| is_nl(byte))
                .unwrap_or(text.len())
        } else {
            0
        };
        if !text.get(length).copied().is_some_and(is_nl) {
            return insert;
        }
        pos = output.len() - text.len() + length + 1;
        if !comment {
            insert = pos;
        }
    }
}

/// Go's `lineAt`: the line that starts at `start`, with its line break.
fn line_at(output: &[u8], start: usize) -> &[u8] {
    let rest = output.get(start..).unwrap_or_default();
    let end = rest.iter().position(|&byte| is_nl(byte));
    rest.get(..end.map_or(rest.len(), |end| end + 1))
        .unwrap_or_default()
}

/// Go's `commentTextAt`: the comment that starts at `start`, without its
/// escapes.
fn comment_text_at(output: &[u8], start: usize) -> &[u8] {
    let rest = output.get(start..).unwrap_or_default();
    let rest = rest.strip_prefix(&[ESCAPE]).unwrap_or(rest);
    let end = rest.iter().position(|&byte| byte == ESCAPE || is_nl(byte));
    rest.get(..end.unwrap_or(rest.len())).unwrap_or_default()
}

/// The constraint that the build lines of the file state, when they
/// state one: that of the only `//go:build` line, or without such a line
/// that of all `// +build` lines together.
fn constraint(p: &Printer<'_>) -> Option<Expr> {
    if let [only] = p.go_build.as_slice() {
        // Go does not look at the error here, so the start of a line
        // that goes wrong after an expression counts as the line.
        return buildconstraint::parse_start(comment_text_at(&p.output, *only));
    }
    if !p.go_build.is_empty() {
        return None;
    }
    let mut all: Option<Expr> = None;
    for &pos in &p.plus_build {
        let next = buildconstraint::parse(comment_text_at(&p.output, pos)).ok()?;
        all = Some(match all {
            Some(all) => all.and(&next),
            None => next,
        });
    }
    all
}

/// The lines that replace all build lines, and a blank line.
fn block(p: &Printer<'_>) -> Vec<u8> {
    let mut block = Vec::new();
    let mut line = |text: &str| {
        block.push(ESCAPE);
        block.extend_from_slice(text.as_bytes());
        block.extend_from_slice(&[ESCAPE, b'\n']);
    };
    if let Some(expr) = constraint(p) {
        line(&format!("//go:build {expr}"));
        if !p.plus_build.is_empty() {
            match expr.plus_build_lines() {
                Ok(lines) => lines.iter().for_each(|text| line(text)),
                Err(error) => line(&format!("// +build error: {error}")),
            }
        }
    } else {
        // No constraint to go by: the lines as they are, together.
        for &pos in p.go_build.iter().chain(&p.plus_build) {
            block.extend_from_slice(line_at(&p.output, pos));
        }
    }
    block.push(b'\n');
    block
}

/// Go's `appendLines`: appends the whole lines `more` to `text` without
/// making two blank lines of one.
fn append_lines(text: &mut Vec<u8>, more: &[u8]) {
    let blank_end = match text.as_slice() {
        [] => true,
        [.., before, last] => is_nl(*before) && is_nl(*last),
        [_] => false,
    };
    let skip = more.first().copied().is_some_and(is_nl) && blank_end;
    text.extend_from_slice(more.get(usize::from(skip)..).unwrap_or_default());
}

/// Go's `fixGoBuildLines`.
pub fn fix_go_build_lines(p: &mut Printer<'_>) {
    if p.go_build.is_empty() && p.plus_build.is_empty() {
        return;
    }
    let mut insert = last_place(&p.output);
    // Earlier in the file is always right: the first build line when it
    // is before that place.
    let before = |first: Option<&usize>| first.copied().filter(|&first| first < insert);
    if let Some(first) = before(p.go_build.first()).or_else(|| before(p.plus_build.first())) {
        insert = first;
    }
    let block = block(p);
    let mut delete: Vec<usize> = p.go_build.iter().chain(&p.plus_build).copied().collect();
    delete.sort_unstable();
    // What is after the place, without the build lines.
    let mut after = Vec::new();
    let mut start = insert;
    for end in delete {
        if end < start {
            continue;
        }
        append_lines(&mut after, p.output.get(start..end).unwrap_or_default());
        start = end + line_at(&p.output, end).len();
    }
    append_lines(&mut after, p.output.get(start..).unwrap_or_default());
    if let [.., before, last] = after.as_slice()
        && is_nl(*before)
        && is_nl(*last)
    {
        after.pop();
    }
    p.output.truncate(insert);
    p.output.extend_from_slice(&block);
    p.output.extend_from_slice(&after);
}
