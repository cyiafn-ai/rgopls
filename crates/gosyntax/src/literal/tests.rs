//! The quoting tables of `strconv`'s `quote_test.go`: `quotetests`,
//! `unquotetests`, `misquoted` and the cases of `TestUnquoteInvalidUTF8`,
//! and the rows of `ftoatests` in its `ftoa_test.go` that have the format
//! `g`.

use std::borrow::Cow;

use super::{
    Prefix, UnquoteError, can_backquote, format_float, is_print, parse_bool, quote, quote_bytes,
    quote_rune, unquote, unquote_bytes, unquote_char, unquote_first, unquote_prefix,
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

/// `below1e23` of Go's tests: the float below 1e23.
const BELOW_1E23: f64 = f64::from_bits(0x44b5_2d02_c7e1_4af5);

/// `above1e23` of Go's tests: the float above 1e23.
const ABOVE_1E23: f64 = f64::from_bits(0x44b5_2d02_c7e1_4af7);

/// A float and the shortest text that reads back to it.
type Shortest = (f64, &'static str);

/// The rows of `ftoatests` with the format `g` and the precision -1.
const SHORTEST: &[Shortest] = &[
    (1.0, "1"),
    (20.0, "20"),
    (1_234_567.8, "1.2345678e+06"),
    (200_000.0, "200000"),
    (2_000_000.0, "2e+06"),
    (1e10, "1e+10"),
    (0.0, "0"),
    (-1.0, "-1"),
    (12.0, "12"),
    (123_456_700.0, "1.234567e+08"),
    (
        f64::from_bits(0x42d8_b5e7_eb11_7e68),
        "1.0867823635813762e+14",
    ),
    (1e23, "1e+23"),
    (BELOW_1E23, "9.999999999999997e+22"),
    (ABOVE_1E23, "1.0000000000000001e+23"),
    (5e-324, "5e-324"),
    (-5e-324, "-5e-324"),
    (32.0, "32"),
    (f64::NAN, "NaN"),
    (f64::INFINITY, "+Inf"),
    (f64::NEG_INFINITY, "-Inf"),
    (f64::MIN_POSITIVE, "2.2250738585072014e-308"),
    (
        f64::from_bits(0x000f_ffff_ffff_ffff),
        "2.225073858507201e-308",
    ),
    (
        f64::from_bits(0x4395_4675_da2b_7e89),
        "3.8326057576481645e+17",
    ),
    (
        f64::from_bits(0xc4de_e27b_def2_2651),
        "-5.8339553793802237e+23",
    ),
    (1.801_439_850_948_199e16, "1.801439850948199e+16"),
    (5.960_464_477_539_063e-8, "5.960464477539063e-08"),
    (1.012e-320, "1.012e-320"),
    // Not in Go's table: where the exponent begins and ends.
    (-0.0, "-0"),
    (0.0001, "0.0001"),
    (0.000_099, "9.9e-05"),
    (999_999.0, "999999"),
    (123.456, "123.456"),
    (0.5, "0.5"),
    (1e100, "1e+100"),
];

/// A float, a number of digits, and the float in that many digits.
type Fixed = (f64, usize, &'static str);

/// The rows of `ftoatests` with the format `g` and a precision.
const FIXED: &[Fixed] = &[
    (1.0, 5, "1"),
    (400.0, 2, "4e+02"),
    (40.0, 2, "40"),
    (4.0, 2, "4"),
    (0.4, 2, "0.4"),
    (0.04, 2, "0.04"),
    (0.004, 2, "0.004"),
    (0.0004, 2, "0.0004"),
    (0.000_04, 2, "4e-05"),
    (0.000_004, 2, "4e-06"),
    (0.0, 5, "0"),
    (-1.0, 5, "-1"),
    (12.0, 5, "12"),
    (123_456_700.0, 5, "1.2346e+08"),
    (1.2345e6, 5, "1.2345e+06"),
    (1e23, 17, "9.9999999999999992e+22"),
    (BELOW_1E23, 17, "9.9999999999999975e+22"),
    (ABOVE_1E23, 17, "1.0000000000000001e+23"),
    (32.0, 0, "3e+01"),
    // Not in Go's table: the six digits that `go/constant` prints.
    (std::f64::consts::E, 6, "2.71828"),
    (999_999.5, 6, "1e+06"),
    (999_999.4, 6, "999999"),
    (100_000.0, 6, "100000"),
    (0.000_123_456_789, 6, "0.000123457"),
    (-1234.5678, 6, "-1234.57"),
    (1e-5, 6, "1e-05"),
    (123_456.0, 3, "1.23e+05"),
];

#[test]
fn floats_print_as_go_prints_them() {
    for &(value, want) in SHORTEST {
        assert_eq!(format_float(value, None), want, "{value:e}");
    }
    for &(value, digits, want) in FIXED {
        assert_eq!(format_float(value, Some(digits)), want, "{value:e}");
    }
}

/// The inside of a rune literal and the value of its first character.
type First = (&'static [u8], u32);

/// What `strconv.UnquoteChar` reads with the quote `'`.
const FIRSTS: &[First] = &[
    (b"a", 97),
    // What follows is not read.
    (b"ab", 97),
    ("\u{263a}".as_bytes(), 0x263a),
    (br"\n", 10),
    (br"\'", 39),
    // A byte, not U+00FF as UTF-8.
    (br"\xff", 255),
    (br"\377", 255),
    (br"\u1234", 0x1234),
    (br"\U0010ffff", 0x0010_ffff),
    // Not UTF-8.
    (b"\xff", 0xfffd),
    (b"\"", 34),
];

#[test]
fn the_first_character_of_a_literal_has_the_value_go_gives_it() {
    for &(text, want) in FIRSTS {
        assert_eq!(unquote_char(text, b'\''), Ok(want), "{}", show(text));
    }
    assert_eq!(unquote_char(b"'", b'"'), Ok(39));
    let wrong: [&[u8]; 9] = [
        b"",
        b"'",
        b"\\",
        br#"\""#,
        br"\400",
        br"\ud800",
        br"\U00110000",
        br"\x1",
        br"\q",
    ];
    for text in wrong {
        let read = unquote_char(text, b'\'');
        assert_eq!(read, Err(UnquoteError::Syntax), "{}", show(text));
    }
}

#[test]
fn the_first_character_of_a_literal_is_as_long_as_go_reads_it() {
    let length = |text: &[u8]| unquote_first(text, b'"').map(|(_, length)| length);
    assert_eq!(length(b"ab"), Ok(1));
    assert_eq!(length("\u{263a}b".as_bytes()), Ok(3));
    assert_eq!(length(br"\nb"), Ok(2));
    assert_eq!(length(br"\xffb"), Ok(4));
    assert_eq!(length(br"\377b"), Ok(4));
    assert_eq!(length(br"\U0010ffffb"), Ok(10));
    assert_eq!(length(b"\xffb"), Ok(1));
    assert_eq!(unquote_first(br"\q", b'`'), Err(UnquoteError::Syntax));
}

/// Upstream's `canbackquotetests`.
#[test]
fn raw_literals_hold_what_go_lets_them_hold() {
    for byte in (0..32).chain([0x7f]) {
        assert_eq!(can_backquote(&[byte]), byte == b'\t', "{byte}");
    }
    let yes: [&[u8]; 5] = [
        br##"' !"#$%&'()*+,-./:;<=>?@[\]^_{|}~"##,
        b"0123456789",
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        b"abcdefghijklmnopqrstuvwxyz",
        "\u{263a}".as_bytes(),
    ];
    for text in yes {
        assert!(can_backquote(text), "{}", show(text));
    }
    let no: [&[u8]; 5] = [
        b"`",
        b"\x80",
        b"a\xe0\xa0z",
        "\u{feff}abc".as_bytes(),
        "a\u{feff}z".as_bytes(),
    ];
    for text in no {
        assert!(!can_backquote(text), "{}", show(text));
    }
}
