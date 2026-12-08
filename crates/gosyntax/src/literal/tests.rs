//! The quoting tables of `strconv`'s `quote_test.go`: `quotetests`,
//! `unquotetests`, `misquoted` and the cases of `TestUnquoteInvalidUTF8`.

use std::borrow::Cow;

use super::{
    Prefix, UnquoteError, is_print, parse_bool, quote, quote_bytes, quote_rune, unquote,
    unquote_bytes, unquote_prefix,
};

/// Bytes and text that belong together: a Go string and its quoted form, or
/// a literal and its value.
type Quoted = (&'static [u8], &'static str);

/// `quotetests`: a string and what `strconv.Quote` makes of it.
const QUOTED: &[Quoted] = &[
    (b"\x07\x08\x0c\r\n\t\x0b", r#""\a\b\f\r\n\t\v""#),
    (b"\\", r#""\\""#),
    (b"abc\xffdef", r#""abc\xffdef""#),
    ("\u{263a}".as_bytes(), "\"☺\""),
    ("\u{10ffff}".as_bytes(), r#""\U0010ffff""#),
    (b"\x04", r#""\x04""#),
    // Spaces that are not printable.
    (
        "!\u{a0}!\u{2000}!\u{3000}!".as_bytes(),
        r#""!\u00a0!\u2000!\u3000!""#,
    ),
    (b"\x7f", r#""\x7f""#),
];

/// A literal and its value as a Go string.
type Unquoted = (&'static str, &'static [u8]);

/// `unquotetests`: a literal and its value.
const UNQUOTED: &[Unquoted] = &[
    (r#""""#, b""),
    (r#""a""#, b"a"),
    (r#""abc""#, b"abc"),
    ("\"☺\"", "☺".as_bytes()),
    (r#""hello world""#, b"hello world"),
    (r#""\xFF""#, b"\xFF"),
    (r#""\377""#, b"\xFF"),
    (r#""\u1234""#, "\u{1234}".as_bytes()),
    (r#""\U00010111""#, "\u{10111}".as_bytes()),
    (r#""\U0001011111""#, "\u{10111}11".as_bytes()),
    (r#""\a\b\f\n\r\t\v\\\"""#, b"\x07\x08\x0c\n\r\t\x0b\\\""),
    (r#""'""#, b"'"),
    ("'a'", b"a"),
    ("'☹'", "☹".as_bytes()),
    (r"'\a'", b"\x07"),
    (r"'\x10'", b"\x10"),
    (r"'\377'", b"\xFF"),
    (r"'\u1234'", "\u{1234}".as_bytes()),
    (r"'\U00010111'", "\u{10111}".as_bytes()),
    (r"'\t'", b"\t"),
    ("' '", b" "),
    (r"'\''", b"'"),
    ("'\"'", b"\""),
    ("``", b""),
    ("`a`", b"a"),
    ("`abc`", b"abc"),
    ("`☺`", "☺".as_bytes()),
    ("`hello world`", b"hello world"),
    (r"`\xFF`", br"\xFF"),
    (r"`\377`", br"\377"),
    (r"`\`", b"\\"),
    ("`\n`", b"\n"),
    ("`\t`", b"\t"),
    ("` `", b" "),
    ("`a\rb`", b"ab"),
];

/// `misquoted`: texts that are no literal.
const MISQUOTED: &[&str] = &[
    "",
    "\"",
    "\"a",
    "\"'",
    "b\"",
    r#""\""#,
    r#""\9""#,
    r#""\19""#,
    r#""\129""#,
    r"'\'",
    r"'\9'",
    r"'\19'",
    r"'\129'",
    "'ab'",
    r#""\x1!""#,
    r#""\U12345678""#,
    r#""\z""#,
    "`",
    "`xxx",
    "``x\r",
    "`\"",
    r#""\'""#,
    r#"'\"'"#,
    "\"\n\"",
    "\"\\n\n\"",
    "'\n'",
    r#""\udead""#,
    r#""\ud83d\ude4f""#,
];

/// `bytes` as printable text, for failure messages.
fn show(bytes: &[u8]) -> String {
    bytes.escape_ascii().to_string()
}

/// Checks both ways of unquoting `literal` against the Go value `want`.
fn assert_unquotes(literal: &str, want: &[u8]) {
    let bytes = unquote_bytes(literal.as_bytes()).map(|value| show(&value));
    assert_eq!(bytes, Ok(show(want)), "unquote_bytes({literal})");
    // As text, a value that is not UTF-8 is an error of its own.
    let text = unquote(literal).map(Cow::into_owned);
    let want = String::from_utf8(want.to_vec()).or(Err(UnquoteError::NotUtf8));
    assert_eq!(text, want, "unquote({literal})");
}

#[test]
fn literals_unquote_to_the_value_go_gives_them() {
    for &(literal, want) in UNQUOTED {
        assert_unquotes(literal, want);
    }
    for &(want, literal) in QUOTED {
        assert_unquotes(literal, want);
    }
}

#[test]
fn text_that_is_no_literal_is_a_syntax_error() {
    for &text in MISQUOTED {
        let name = show(text.as_bytes());
        assert_eq!(unquote(text), Err(UnquoteError::Syntax), "unquote({name})");
        let bytes = unquote_bytes(text.as_bytes());
        assert_eq!(bytes, Err(UnquoteError::Syntax), "unquote_bytes({name})");
    }
    assert_eq!(
        UnquoteError::Syntax.to_string(),
        "invalid syntax",
        "Go's text"
    );
}

/// `text` followed by the characters that matter inside a literal, without
/// the quote `text` starts with: what Go's test of `QuotedPrefix` appends.
fn with_suffix(text: &str) -> Vec<u8> {
    let suffix = "\n\r\\\"`'".bytes();
    let first = text.as_bytes().first().copied();
    let mut longer = text.as_bytes().to_vec();
    longer.extend(suffix.filter(|&byte| Some(byte) != first));
    longer
}

#[test]
fn a_literal_is_found_before_what_follows_it() {
    let unquoted = UNQUOTED.iter().copied();
    let quoted = QUOTED.iter().map(|&(want, literal)| (literal, want));
    for (literal, want) in unquoted.chain(quoted) {
        let longer = with_suffix(literal);
        let got = unquote_prefix(&longer).map(|prefix| (show(&prefix.value), prefix.len));
        assert_eq!(got, Ok((show(want), literal.len())), "{literal}");
    }
}

#[test]
fn a_prefix_of_text_that_is_no_literal_is_a_literal_or_nothing() {
    let mut found = 0;
    for &text in MISQUOTED {
        let longer = with_suffix(text);
        if let Ok(Prefix { value, len }) = unquote_prefix(&longer) {
            let prefix = longer.get(..len).unwrap_or_default();
            let whole = unquote_bytes(prefix).map(|value| show(&value));
            assert_eq!(whole, Ok(show(&value)), "{}", show(prefix));
            assert!(len < text.len(), "{}", show(prefix));
            found += 1;
        }
    }
    // Such as the literal `"\""` before a third quote.
    assert_ne!(found, 0);
    assert_eq!(unquote_prefix(b""), Err(UnquoteError::Syntax), "empty");
    assert_eq!(unquote_prefix(b"x\"\""), Err(UnquoteError::Syntax), "later");
}

/// `TestUnquoteInvalidUTF8`: a byte that is not UTF-8 becomes U+FFFD.
#[test]
fn invalid_utf8_in_a_literal_is_replaced_as_go_replaces_it() {
    let cases: [Quoted; 4] = [
        (b"\"foo\"", "foo"),
        (b"\"\xc0\"", "\u{fffd}"),
        (b"\"a\xc0\"", "a\u{fffd}"),
        (b"\"\\t\xc0\"", "\t\u{fffd}"),
    ];
    for (literal, want) in cases {
        let got = unquote_bytes(literal).map(|value| show(&value));
        assert_eq!(got, Ok(show(want.as_bytes())), "{}", show(literal));
    }
    assert_eq!(unquote_bytes(b"\"foo"), Err(UnquoteError::Syntax), "open");
}

#[test]
fn a_value_that_needs_no_decoding_borrows_from_the_literal() {
    for literal in ["\"abc\"", "'☺'", "`a\\b`", "\"\""] {
        let borrowed = matches!(unquote(literal), Ok(Cow::Borrowed(_)));
        assert!(borrowed, "unquote({literal}) allocates");
        let borrowed = matches!(unquote_bytes(literal.as_bytes()), Ok(Cow::Borrowed(_)));
        assert!(borrowed, "unquote_bytes({literal}) allocates");
    }
    let decoded = matches!(unquote("\"a\\n\""), Ok(Cow::Owned(_)));
    assert!(decoded, "an escape is decoded into a new string");
}

#[test]
fn strings_quote_to_the_literal_go_writes() {
    for &(text, want) in QUOTED {
        assert_eq!(quote_bytes(text), want, "quote_bytes({})", show(text));
        if let Ok(text) = str::from_utf8(text) {
            assert_eq!(quote(text), want, "quote({})", show(text.as_bytes()));
        }
    }
    assert_eq!(
        quote("a \"b\" 世界\u{feff}"),
        r#""a \"b\" 世界\ufeff""#,
        "mixed"
    );
    assert_eq!(quote_bytes(b"\xe4\xb8"), r#""\xe4\xb8""#, "a cut character");
}

#[test]
fn runes_quote_to_the_literal_go_writes() {
    let cases = [
        ('a', "'a'"),
        ('\x07', "'\\a'"),
        ('\\', "'\\\\'"),
        ('\'', "'\\''"),
        ('"', "'\"'"),
        ('\u{ff}', "'ÿ'"),
        ('\u{263a}', "'☺'"),
        ('\u{fffd}', "'\u{fffd}'"),
        ('\u{10ffff}', "'\\U0010ffff'"),
        ('\x04', "'\\x04'"),
        ('\u{a0}', "'\\u00a0'"),
        ('\u{2000}', "'\\u2000'"),
        ('\u{3000}', "'\\u3000'"),
    ];
    for (ch, want) in cases {
        assert_eq!(quote_rune(ch), want, "U+{:04X}", u32::from(ch));
        let printable = want.chars().count() == 3 || ch == '\\' || ch == '\'';
        assert_eq!(is_print(ch), printable, "is_print U+{:04X}", u32::from(ch));
    }
}

/// The table of `TestParseBool` in Go's `strconv/atob_test.go`.
#[test]
fn booleans_parse_as_go_parses_them() {
    for yes in ["1", "t", "T", "true", "TRUE", "True"] {
        assert_eq!(parse_bool(yes), Some(true), "{yes}");
    }
    for no in ["0", "f", "F", "false", "FALSE", "False"] {
        assert_eq!(parse_bool(no), Some(false), "{no}");
    }
    for neither in ["", "asdf", "tRUE", "yes", "2", " true"] {
        assert_eq!(parse_bool(neither), None, "{neither}");
    }
}
