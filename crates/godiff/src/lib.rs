//! The edits that turn one text into another, as gopls computes them:
//! `diff.Strings` and `diff.Bytes` of x/tools' `internal/diff`.
//!
//! gopls answers formatting and many code actions with these edits, so
//! they have to be Go's edits, not merely edits that give the same
//! text. Go diffs bytes when both texts are ASCII and characters
//! otherwise, with Myers' algorithm stopped after 50 steps from either
//! end (`lcs`).

mod lcs;

#[cfg(test)]
mod tests;

/// One edit: the bytes `start..end` of the old text give way to `new`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// Where the bytes that go start.
    pub start: usize,
    /// Where they end.
    pub end: usize,
    /// What stands there instead.
    pub new: String,
}

/// The edits that turn `before` into `after`, in order and apart:
/// Go's `diff.Bytes`, which `diff.Strings` equals.
///
/// A text that is not UTF-8 is diffed as Go diffs it: each byte that
/// starts no encoding is U+FFFD, and its length then counts as the
/// three bytes of U+FFFD, so the offsets of later edits are off as
/// Go's are.
#[must_use]
pub fn diff(before: &[u8], after: &[u8]) -> Vec<Edit> {
    if before == after {
        return Vec::new();
    }
    if before.is_ascii() && after.is_ascii() {
        let diffs = lcs::diff(before, after);
        return diffs
            .into_iter()
            .map(|diff| Edit {
                start: diff.start,
                end: diff.end,
                new: after
                    .get(diff.repl_start..diff.repl_end)
                    .unwrap_or_default()
                    .iter()
                    .copied()
                    .map(char::from)
                    .collect(),
            })
            .collect();
    }
    let before: Vec<char> = gounicode::lossy(before).chars().collect();
    let after: Vec<char> = gounicode::lossy(after).chars().collect();
    let diffs = lcs::diff(&before, &after);
    let width = |chars: &[char]| chars.iter().map(|ch| ch.len_utf8()).sum::<usize>();
    let (mut last_end, mut offset) = (0, 0);
    diffs
        .into_iter()
        .map(|diff| {
            offset += width(before.get(last_end..diff.start).unwrap_or_default());
            let start = offset;
            offset += width(before.get(diff.start..diff.end).unwrap_or_default());
            last_end = diff.end;
            let new = after
                .get(diff.repl_start..diff.repl_end)
                .unwrap_or_default();
            Edit {
                start,
                end: offset,
                new: new.iter().collect(),
            }
        })
        .collect()
}
