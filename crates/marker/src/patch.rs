//! Unified diffs: upstream's `diff.ApplyUnified`, and a writer that
//! stands in for `diff.Lines` with `diff.ToUnified`.

use goregexp::Regex;
use gosyntax::literal::quote_bytes;

/// The two lines that `diff.ToUnified` writes before the first change.
pub const HEADER: &str = "--- before\n+++ after\n";

/// What upstream writes after a line that does not end in a newline.
const NO_NEWLINE: &[u8] = b"\n\\ No newline at end of file\n";

/// One side of the line `@@ -old +new @@`, as `diff.ToUnified` writes it.
fn side(sign: char, line: usize, count: usize) -> String {
    if count > 1 {
        format!(" {sign}{line},{count}")
    } else if line == 1 && count == 0 {
        format!(" {sign}0,0")
    } else {
        format!(" {sign}{line}")
    }
}

/// A unified diff that turns `before` into `after`, without its header
/// and without lines of context. It is empty when the two are equal.
///
/// Upstream writes the smallest diff. This one is a single change, from
/// the first line that differs to the last: the same text when one run of
/// lines changed, and as good to [`apply`] when more did.
pub fn unified(before: &[u8], after: &[u8]) -> Vec<u8> {
    let newline = |byte: &u8| *byte == b'\n';
    let old: Vec<&[u8]> = before.split_inclusive(newline).collect();
    let new: Vec<&[u8]> = after.split_inclusive(newline).collect();
    let equal = |(old, new): &(&&[u8], &&[u8])| old == new;
    let head = old.iter().zip(&new).take_while(equal).count();
    let (old, new) = (
        old.get(head..).unwrap_or_default(),
        new.get(head..).unwrap_or_default(),
    );
    let tail = old.iter().rev().zip(new.iter().rev());
    let tail = tail.take_while(equal).count();
    let (old, new) = (
        old.get(..old.len() - tail).unwrap_or_default(),
        new.get(..new.len() - tail).unwrap_or_default(),
    );
    if old.is_empty() && new.is_empty() {
        return Vec::new();
    }
    let (from, to) = (
        side('-', head + 1, old.len()),
        side('+', head + 1, new.len()),
    );
    let mut diff = format!("@@{from}{to} @@\n").into_bytes();
    for (sign, lines) in [(b'-', old), (b'+', new)] {
        for line in lines {
            diff.push(sign);
            diff.extend_from_slice(line);
            if !line.ends_with(b"\n") {
                diff.extend_from_slice(NO_NEWLINE);
            }
        }
    }
    diff
}

/// The number of the first line that a line `@@ -first... @@` of a diff
/// changes.
fn first_line(header: &[u8]) -> Option<usize> {
    let pattern = Regex::new(r"@@ -(\d+).* @@").ok()?;
    let digits = pattern.captures(header)?.get(1)?;
    let digits = header.get(digits.start..digits.end)?;
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// `before` with the unified diff `diff` applied, as upstream applies
/// one: lines are told apart by their first byte, a line of context is an
/// error, and nothing checks that a removed line is the line the diff
/// names.
///
/// # Errors
///
/// When a line of the diff is not one of a diff without context, in
/// upstream's words. Upstream panics where a line that starts with `@`
/// names no line, or one after the end of `before`.
pub fn apply(diff: &[u8], before: &[u8]) -> Result<Vec<u8>, String> {
    let before: Vec<&[u8]> = before.split(|&byte| byte == b'\n').collect();
    let mut after: Vec<&[u8]> = Vec::new();
    let mut left = 0_usize;
    for line in diff.split(|&byte| byte == b'\n') {
        match line.first() {
            None => {}
            Some(b'@') => {
                let first = first_line(line)
                    .ok_or_else(|| format!("missing line number in {}", quote_bytes(line)))?;
                let unchanged = before.get(left..first.saturating_sub(1).max(left));
                let unchanged = unchanged.ok_or_else(|| {
                    let line = quote_bytes(line);
                    format!("{line} starts after the end of the file")
                })?;
                after.extend_from_slice(unchanged);
                left += unchanged.len();
            }
            Some(b'+') if line.starts_with(b"+++ ") => {}
            Some(b'+') => after.push(line.get(1..).unwrap_or_default()),
            Some(b'-') if line.starts_with(b"--- ") => {}
            Some(b'-') => left += 1,
            Some(b' ') => return Err(format!("unexpected line {}", quote_bytes(line))),
            Some(_) => {
                let diff = String::from_utf8_lossy(diff);
                return Err(format!("invalid unified diff: <<{diff}>>"));
            }
        }
    }
    after.extend_from_slice(before.get(left..).unwrap_or_default());
    Ok(after.join(&b'\n'))
}

#[cfg(test)]
mod tests {
    use super::{apply, unified};

    /// Before, after, and the diff between them.
    const DIFFS: [[&str; 3]; 9] = [
        ["", "", ""],
        ["a\n", "a\n", ""],
        ["", "a\nb\n", "@@ -0,0 +1,2 @@\n+a\n+b\n"],
        ["a\nb\n", "", "@@ -1,2 +0,0 @@\n-a\n-b\n"],
        ["a\n", "", "@@ -1 +0,0 @@\n-a\n"],
        ["a\nb\nc\n", "a\nB\nc\n", "@@ -2 +2 @@\n-b\n+B\n"],
        ["a\nc\n", "a\nb\nc\n", "@@ -2 +2 @@\n+b\n"],
        ["a\nb\nc\nd\n", "a\nd\n", "@@ -2,2 +2 @@\n-b\n-c\n"],
        [
            "a\nb\nc\nd\ne\n",
            "a\nB\nc\nD\ne\n",
            "@@ -2,3 +2,3 @@\n-b\n-c\n-d\n+B\n+c\n+D\n",
        ],
    ];

    #[test]
    fn a_diff_is_written_and_applied() {
        for [before, after, diff] in DIFFS {
            let written = unified(before.as_bytes(), after.as_bytes());
            assert_eq!(String::from_utf8_lossy(&written), diff, "{before:?}");
            let applied = apply(diff.as_bytes(), before.as_bytes());
            let applied = applied.map(|text| String::from_utf8_lossy(&text).into_owned());
            assert_eq!(applied.as_deref(), Ok(after), "{before:?}");
        }
    }

    #[test]
    fn a_last_line_without_a_newline_is_marked() {
        let written = unified(b"a\nb", b"a\nc");
        let want =
            "@@ -2 +2 @@\n-b\n\\ No newline at end of file\n+c\n\\ No newline at end of file\n";
        assert_eq!(String::from_utf8_lossy(&written), want);
    }

    /// A diff, what it is applied to, and the result.
    const APPLIED: [[&str; 3]; 9] = [
        ["--- before\n+++ after\n@@ -1 +1 @@\n-a\n+b\n", "a\n", "b\n"],
        ["+x\n", "a\n", "x\na\n"],
        ["-anything\n", "a\nb\n", "b\n"],
        ["@@ -3,9 +3 @@ func f\n+x", "a\nb\nc", "a\nb\nx\nc"],
        [
            "@@ -2 +2 @@\n-b\n@@ -1 +1 @@\n+x\n",
            "a\nb\nc\n",
            "a\nx\nc\n",
        ],
        ["@@ -1 +1 @@\n a\n", "a\n", "error: unexpected line \" a\""],
        [
            "\\ No newline\n",
            "a\n",
            "error: invalid unified diff: <<\\ No newline\n>>",
        ],
        [
            "@@ nothing\n",
            "a\n",
            "error: missing line number in \"@@ nothing\"",
        ],
        [
            "@@ -9 +9 @@\n",
            "a\n",
            "error: \"@@ -9 +9 @@\" starts after the end of the file",
        ],
    ];

    #[test]
    fn a_diff_is_applied_as_upstream_applies_it() {
        for [diff, before, want] in APPLIED {
            let got = match apply(diff.as_bytes(), before.as_bytes()) {
                Ok(text) => String::from_utf8_lossy(&text).into_owned(),
                Err(error) => format!("error: {error}"),
            };
            assert_eq!(got, want, "{diff:?}");
        }
    }
}
