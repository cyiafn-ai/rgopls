//! Shell patterns over file names: Go's `path.Match` and
//! `filepath.Glob`, which decide what a `//go:embed` pattern matches.

use gopath::join;
use gounicode::decode_first;

use super::files::Files;
use super::needs::Step;
use super::tree::Tree;

/// A pattern that is not well formed: Go's `ErrBadPattern`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadPattern;

/// What a check of a pattern gives.
pub type Checked<T> = Result<T, BadPattern>;

/// The start of a text, as some value, and what follows it.
struct Cut<'t, T> {
    /// The start.
    head: T,
    /// What follows.
    rest: &'t [u8],
}

/// A part of a pattern up to its next star.
struct Chunk<'p> {
    /// Whether stars are before it.
    is_starred: bool,
    /// The part, which has no star outside a class.
    text: &'p [u8],
    /// What follows it.
    rest: &'p [u8],
}

/// Go's `scanChunk`: the first chunk of `pattern`.
fn scan_chunk(pattern: &[u8]) -> Chunk<'_> {
    let stars = pattern.iter().take_while(|&&byte| byte == b'*').count();
    let pattern = pattern.get(stars..).unwrap_or_default();
    let mut in_class = false;
    let mut end = 0;
    while let Some(&byte) = pattern.get(end) {
        match byte {
            b'\\' if end + 1 < pattern.len() => end += 1,
            b'[' => in_class = true,
            b']' => in_class = false,
            b'*' if !in_class => break,
            _ => {}
        }
        end += 1;
    }
    let (text, rest) = pattern.split_at_checked(end).unwrap_or((pattern, &[]));
    Chunk {
        is_starred: stars > 0,
        text,
        rest,
    }
}

/// The first character of `text` as Go decodes it, and what follows.
fn first_rune(text: &[u8]) -> Cut<'_, char> {
    let (head, width) = decode_first(text).unwrap_or((char::REPLACEMENT_CHARACTER, 1));
    Cut {
        head,
        rest: text.get(width..).unwrap_or_default(),
    }
}

/// Go's `getEsc`: one character of a class, which a backslash may
/// precede, and what follows it.
fn class_rune(chunk: &[u8]) -> Checked<Cut<'_, char>> {
    let chunk = match chunk.split_first() {
        None | Some((b'-' | b']', _) | (b'\\', [])) => return Err(BadPattern),
        Some((b'\\', escaped)) => escaped,
        Some(_) => chunk,
    };
    let (head, width) = decode_first(chunk).ok_or(BadPattern)?;
    let rest = chunk.get(width..).unwrap_or_default();
    // A byte that is no UTF-8 decodes as U+FFFD of width one.
    let is_invalid = head == char::REPLACEMENT_CHARACTER && width == 1;
    if is_invalid || rest.is_empty() {
        return Err(BadPattern);
    }
    Ok(Cut { head, rest })
}

/// The class at the start of `chunk`, after its `[`: whether `rune` is
/// in it, and what follows its `]`.
fn match_class(chunk: &[u8], rune: Option<char>) -> Checked<Cut<'_, bool>> {
    let (is_negated, mut chunk) = match chunk.split_first() {
        Some((b'^', rest)) => (true, rest),
        Some(_) | None => (false, chunk),
    };
    let mut is_in = false;
    let mut has_range = false;
    loop {
        if let Some((b']', rest)) = chunk.split_first()
            && has_range
        {
            return Ok(Cut {
                head: is_in != is_negated,
                rest,
            });
        }
        let low = class_rune(chunk)?;
        let first = low.head;
        let high = match low.rest.split_first() {
            Some((b'-', after)) => class_rune(after)?,
            Some(_) | None => low,
        };
        is_in |= rune.is_some_and(|rune| first <= rune && rune <= high.head);
        has_range = true;
        chunk = high.rest;
    }
}

/// Go's `matchChunk`: what is left of `name` after the start of it that
/// matches `chunk`, a pattern without a star, or `None` where it does
/// not match. The chunk is checked to its end either way.
fn match_chunk<'n>(mut chunk: &[u8], name: &'n [u8]) -> Checked<Option<&'n [u8]>> {
    let mut left = Some(name);
    while let Some((&first, rest)) = chunk.split_first() {
        left = left.filter(|name| !name.is_empty());
        match first {
            b'[' => {
                let rune = left.map(first_rune);
                let class = match_class(rest, rune.as_ref().map(|rune| rune.head))?;
                left = rune.filter(|_| class.head).map(|rune| rune.rest);
                chunk = class.rest;
            }
            b'?' => {
                let one = left.filter(|name| !name.starts_with(b"/"));
                left = one.map(|name| first_rune(name).rest);
                chunk = rest;
            }
            _ => {
                let (literal, after) = match (first, rest.split_first()) {
                    (b'\\', None) => return Err(BadPattern),
                    (b'\\', Some((&escaped, after))) => (escaped, after),
                    _ => (first, rest),
                };
                left = left.and_then(|name| name.strip_prefix(&[literal]));
                chunk = after;
            }
        }
    }
    Ok(left)
}

/// What is left of `name` after a start that matches `chunk`, where the
/// match has to reach the end of the name when `is_last` says that the
/// pattern ends with the chunk.
fn match_part<'n>(chunk: &[u8], name: &'n [u8], is_last: bool) -> Checked<Option<&'n [u8]>> {
    let left = match_chunk(chunk, name)?;
    Ok(left.filter(|left| left.is_empty() || !is_last))
}

/// The same as [`match_part`], after letting a star take what it can of
/// `name` up to a slash.
fn match_after_star<'n>(chunk: &[u8], name: &'n [u8], is_last: bool) -> Checked<Option<&'n [u8]>> {
    let mut skipped = name;
    while let Some((&byte, tail)) = skipped.split_first() {
        if byte == b'/' {
            break;
        }
        skipped = tail;
        if let Some(left) = match_part(chunk, tail, is_last)? {
            return Ok(Some(left));
        }
    }
    Ok(None)
}

/// Go's `path.Match`: whether the whole of `name` matches the shell
/// pattern `pattern`.
///
/// # Errors
///
/// [`BadPattern`] where `pattern` is not well formed, as far as Go
/// reads it before it knows the answer.
pub fn matches(mut pattern: &[u8], mut name: &[u8]) -> Checked<bool> {
    while !pattern.is_empty() {
        let chunk = scan_chunk(pattern);
        pattern = chunk.rest;
        if chunk.is_starred && chunk.text.is_empty() {
            return Ok(!name.contains(&b'/'));
        }
        let is_last = pattern.is_empty();
        let mut left = match_part(chunk.text, name, is_last)?;
        if left.is_none() && chunk.is_starred {
            left = match_after_star(chunk.text, name, is_last)?;
        }
        let Some(left) = left else {
            // The rest of the pattern is still checked.
            while !pattern.is_empty() {
                let chunk = scan_chunk(pattern);
                pattern = chunk.rest;
                match_chunk(chunk.text, b"")?;
            }
            return Ok(false);
        };
        name = left;
    }
    Ok(name.is_empty())
}

/// Whether a pattern has a character that is not for itself.
fn has_meta(pattern: &str) -> bool {
    pattern.contains(['*', '?', '[', '\\'])
}

/// Go's `QuoteGlob`: `path` as a pattern that matches only itself.
pub fn quote_glob(path: &str) -> String {
    let mut quoted = String::with_capacity(path.len());
    for ch in path.chars() {
        if matches!(ch, '*' | '?' | '[' | ']') {
            quoted.push('\\');
        }
        quoted.push(ch);
    }
    quoted
}

/// Adds to `found` the entries of the directory `dir` whose names match
/// `pattern`.
fn glob_dir<F: Files>(
    tree: &mut Tree<'_, F>,
    dir: &str,
    pattern: &str,
    found: &mut Vec<String>,
) -> Step<Checked<()>> {
    let Some(id) = tree.open(dir)? else {
        return Ok(Ok(()));
    };
    let entries = tree.dir(id).map_or(&[][..], |dir| &dir.entries);
    for entry in entries {
        match matches(pattern.as_bytes(), entry.name.as_bytes()) {
            Ok(true) => found.push(join(dir, &entry.name)),
            Ok(false) => {}
            Err(bad) => return Ok(Err(bad)),
        }
    }
    Ok(Ok(()))
}

/// Go's `filepath.Glob`: the paths that match `pattern`, in Go's order.
///
/// Go matches the directory part of a pattern by calling itself. Here
/// the names after that part wait in a list, so that a pattern of many
/// elements needs no deep stack.
pub fn glob<F: Files>(tree: &mut Tree<'_, F>, pattern: &str) -> Step<Checked<Vec<String>>> {
    let mut names: Vec<&str> = Vec::new();
    let mut rest = pattern;
    // Down to the longest start of the pattern that names its
    // directory outright.
    let first = loop {
        if let Err(bad) = matches(rest.as_bytes(), b"") {
            return Ok(Err(bad));
        }
        if !has_meta(rest) {
            let is_there = tree.kind(rest)?.is_some();
            break if is_there {
                vec![rest.to_owned()]
            } else {
                Vec::new()
            };
        }
        let (dir, name) = rest.rsplit_once('/').unwrap_or(("", rest));
        let dir = if dir.is_empty() { "/" } else { dir };
        if !has_meta(dir) {
            let mut found = Vec::new();
            match glob_dir(tree, dir, name, &mut found)? {
                Ok(()) => break found,
                Err(bad) => return Ok(Err(bad)),
            }
        }
        if dir == rest {
            return Ok(Err(BadPattern));
        }
        names.push(name);
        rest = dir;
    };
    // Back up: each name is matched in the directories found so far.
    let mut dirs = first;
    while let Some(name) = names.pop() {
        let mut found = Vec::new();
        for dir in &dirs {
            if let Err(bad) = glob_dir(tree, dir, name, &mut found)? {
                return Ok(Err(bad));
            }
        }
        dirs = found;
    }
    Ok(Ok(dirs))
}

#[cfg(test)]
mod tests {
    use super::{BadPattern, Checked, matches, quote_glob};
    use crate::tests::limited;

    /// Asserts what matching each pattern against its name gives.
    fn check(table: &[(&str, &str)], wanted: Checked<bool>) {
        for (pattern, name) in table {
            let got = matches(pattern.as_bytes(), name.as_bytes());
            assert_eq!(got, wanted, "{pattern} on {name}");
        }
    }

    // The three tests below hold the table of Go's own test of
    // `path.Match`.

    #[test]
    fn names_match_as_go_matches_them() {
        limited(|| {
            let table: [(&str, &str); 22] = [
                ("abc", "abc"),
                ("*", "abc"),
                ("*c", "abc"),
                ("a*", "a"),
                ("a*", "abc"),
                ("a*/b", "abc/b"),
                ("a*b*c*d*e*/f", "axbxcxdxe/f"),
                ("a*b*c*d*e*/f", "axbxcxdxexxx/f"),
                ("a*b?c*x", "abxbbxdbxebxczzx"),
                ("ab[c]", "abc"),
                ("ab[b-d]", "abc"),
                ("ab[^e-g]", "abc"),
                ("a\\*b", "a*b"),
                ("a?b", "a\u{263a}b"),
                ("a[^a]b", "a\u{263a}b"),
                ("[a-\u{3b6}]*", "\u{3b1}"),
                ("[\\]a]", "]"),
                ("[\\-]", "-"),
                ("[x\\-]", "x"),
                ("[x\\-]", "-"),
                ("[\\-x]", "x"),
                ("[\\-x]", "-"),
            ];
            check(&table, Ok(true));
            check(&[("*x", "xxx")], Ok(true));
            // A star in a class is a character, and ends no chunk.
            check(&[("a[*]b", "a*b"), ("[*]*", "*x")], Ok(true));
            check(&[("a[*]b", "ab")], Ok(false));
        });
    }

    #[test]
    fn names_differ_as_go_has_them_differ() {
        limited(|| {
            let table: [(&str, &str); 16] = [
                ("a*", "ab/c"),
                ("a*/b", "a/c/b"),
                ("a*b*c*d*e*/f", "axbxcxdxe/xxx/f"),
                ("a*b*c*d*e*/f", "axbxcxdxexxx/fff"),
                ("a*b?c*x", "abxbbxdbxebxczzy"),
                ("ab[e-g]", "abc"),
                ("ab[^c]", "abc"),
                ("ab[^b-d]", "abc"),
                ("a\\*b", "ab"),
                ("a???b", "a\u{263a}b"),
                ("a[^a][^a][^a]b", "a\u{263a}b"),
                ("*[a-\u{3b6}]", "A"),
                ("a?b", "a/b"),
                ("a*b", "a/b"),
                ("[x\\-]", "z"),
                ("[\\-x]", "a"),
            ];
            check(&table, Ok(false));
        });
    }

    #[test]
    fn bad_patterns_are_refused_as_go_refuses_them() {
        limited(|| {
            let table: [(&str, &str); 15] = [
                ("[]a]", "]"),
                ("[-]", "-"),
                ("[x-]", "x"),
                ("[x-]", "-"),
                ("[x-]", "z"),
                ("[-x]", "x"),
                ("[-x]", "-"),
                ("[-x]", "a"),
                ("\\", "a"),
                ("[a-b-c]", "a"),
                ("[", "a"),
                ("[^", "a"),
                ("[^bc", "a"),
                ("a[", "a"),
                ("a[", "ab"),
            ];
            check(&table, Err(BadPattern));
            // A class without an end, and one after a mismatch.
            check(&[("a[", "x"), ("a/b[", "x")], Err(BadPattern));
            // A class with a byte that is no UTF-8.
            for pattern in [&b"[\xffa]"[..], b"[a\xff]"] {
                assert_eq!(matches(pattern, b"a"), Err(BadPattern), "{pattern:?}");
            }
        });
    }

    #[test]
    fn a_quoted_path_matches_itself() {
        limited(|| {
            let path = "/a*b/c?[d]";
            let quoted = quote_glob(path);
            assert_eq!(quoted, "/a\\*b/c\\?\\[d\\]", "quoted");
            assert_eq!(
                matches(quoted.as_bytes(), path.as_bytes()),
                Ok(true),
                "the whole path"
            );
            assert_eq!(matches(b"c\\?\\[d\\]", b"c?[d]"), Ok(true), "one element");
        });
    }
}
