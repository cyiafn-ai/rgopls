//! The import comment of a package clause, `package p // import "path"`:
//! Go's `findImportComment`.
//!
//! `go/build` reads it only when asked, which the `go` command does
//! outside modules. It goes by bytes, not by the parser, so it finds a
//! comment in a file that does not parse.

use gounicode::{decode_first, is_letter, trim_space};

/// Where `text` first has `wanted`.
fn index(text: &[u8], wanted: &[u8]) -> Option<usize> {
    text.windows(wanted.len())
        .position(|window| window == wanted)
}

/// `data` without the spaces and comments it starts with: Go's
/// `skipSpaceOrComment`. Nothing is left of a comment that does not end.
fn skip_space_or_comment(mut data: &[u8]) -> &[u8] {
    loop {
        data = match data {
            [b' ' | b'\t' | b'\r' | b'\n', rest @ ..] => rest,
            [b'/', b'/', ..] => match index(data, b"\n") {
                Some(end) => data.get(end.saturating_add(1)..).unwrap_or_default(),
                None => return &[],
            },
            [b'/', b'*', rest @ ..] => match index(rest, b"*/") {
                Some(end) => rest.get(end.saturating_add(2)..).unwrap_or_default(),
                None => return &[],
            },
            _ => return data,
        };
    }
}

/// A word and what follows it.
struct Word<'a> {
    /// The word: letters, digits and `_`.
    text: &'a [u8],
    /// The bytes after it.
    rest: &'a [u8],
}

/// The word that `data` starts with after spaces and comments, and what
/// follows it: Go's `parseWord`.
fn parse_word(data: &[u8]) -> Option<Word<'_>> {
    let data = skip_space_or_comment(data);
    let mut rest = data;
    while let Some((ch, size)) = decode_first(rest)
        && (is_letter(ch) || ch.is_ascii_digit() || ch == '_')
    {
        rest = rest.get(size..).unwrap_or_default();
    }
    let text = data.get(..data.len().saturating_sub(rest.len()))?;
    (!text.is_empty()).then_some(Word { text, rest })
}

/// What follows the word `import` in a comment on the line of the
/// package clause of `header`, the start of a Go file. It is the text as
/// written, which is meant to be a quoted import path.
pub fn find(header: &[u8]) -> Option<&[u8]> {
    let clause = parse_word(header)?;
    if clause.text != b"package" {
        return None;
    }
    let data = parse_word(clause.rest)?.rest;
    let blank = |byte: &u8| matches!(byte, b' ' | b'\t' | b'\r');
    let start = data.iter().position(|byte| !blank(byte));
    let data = start.and_then(|start| data.get(start..))?;
    let comment = if let Some(rest) = data.strip_prefix(b"//") {
        index(rest, b"\n").map_or(rest, |end| rest.get(..end).unwrap_or_default())
    } else {
        let rest = data.strip_prefix(b"/*")?;
        let inside = rest.get(..index(rest, b"*/")?)?;
        if inside.contains(&b'\n') {
            return None;
        }
        inside
    };
    let word = parse_word(trim_space(comment))?;
    (word.text == b"import").then(|| trim_space(word.rest))
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn an_import_comment_is_found_on_the_line_of_the_package_clause() {
        for (header, wanted) in [
            ("package p // import \"x/y\"\n", Some("\"x/y\"")),
            ("package p /* import \"x/y\" */\n", Some("\"x/y\"")),
            ("package p // import \"x/y\"", Some("\"x/y\"")),
            (
                "// A comment.\n\n/* More. */ package p // import `x`\n",
                Some("`x`"),
            ),
            ("package p\t \r// import   x y  \n", Some("x y")),
            ("package p // import\n", Some("")),
            ("package p // /* a */ import \"x\"\n", Some("\"x\"")),
            ("\r\n\rpackage p // import \"x\"\n", Some("\"x\"")),
            ("package p //\u{c}\u{a0}import \"x\"\n", Some("\"x\"")),
            ("/*package p // import \"x\"\n", None),
            (
                "package p /* import \"x\" */ // import \"y\"\n",
                Some("\"x\""),
            ),
            ("package é9_ //import\"x\"\n", Some("\"x\"")),
            ("package p\n// import \"x\"\n", None),
            ("package p /* import \"x\"\n*/\n", None),
            ("package p /* import \"x\"", None),
            ("package p // // import \"x\"\n", None),
            ("package p // imports \"x\"\n", None),
            ("package p; // import \"x\"\n", None),
            ("package // import \"x\"\n", None),
            ("packages p // import \"x\"\n", None),
            ("package p", None),
            ("/* never ends package p // import \"x\"\n", None),
            ("", None),
        ] {
            let found = find(header.as_bytes());
            assert_eq!(found, wanted.map(str::as_bytes), "{header:?}");
        }
    }
}
