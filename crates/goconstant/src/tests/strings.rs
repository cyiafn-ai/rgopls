//! `TestString`, `TestStringLen` and `BenchmarkStringAdd`: the two
//! texts of a value, and strings that are concatenations.

use gosyntax::token::Token;

use super::{UPSTREAM, val};
use crate::{Value, binary_op, make_string, make_unknown, string_len, string_val};

/// A row of upstream's `stringTests`: what `val` reads, the short text
/// and the exact one.
type Row = [&'static str; 3];

/// The float of 512 bits nearest to 1e9999, as upstream writes it.
const HUGE: &str = "0x.f8d4a9da224650a8cb2959e10d985ad92adbd44c62917e608b1f24c0e1b76b6f61edffeb15c135a4b601637315f7662f325f82325422b244286a07663c9415d2p+33216";

/// The float of 512 bits nearest to 1e-9999, as upstream writes it.
const TINY: &str = "0x.83b01ba6d8c0425eec1b21e96f7742d63c2653ed0a024cf8a2f9686df578d7b07d7a83d84df6a2ec70a921d1f6cd5574893a7eda4d28ee719e13a5dce2700759p-33215";

/// The value of `math.E` as upstream writes it, and as a fraction.
const E: &str = "2.71828182845904523536028747135266249775724709369995957496696763";
const E_EXACT: &str = "271828182845904523536028747135266249775724709369995957496696763/100000000000000000000000000000000000000000000000000000000000000";

/// The rows of `stringTests` that are written without an expression.
const ROWS: &[Row] = &[
    ["", "unknown", "unknown"],
    ["0x", "unknown", "unknown"],
    ["'", "unknown", "unknown"],
    ["1f0", "unknown", "unknown"],
    ["unknown", "unknown", "unknown"],
    ["true", "true", "true"],
    ["false", "false", "false"],
    [r#""""#, r#""""#, r#""""#],
    [r#""foo""#, r#""foo""#, r#""foo""#],
    ["0", "0", "0"],
    ["-1", "-1", "-1"],
    ["12345", "12345", "12345"],
    [
        "-12345678901234567890",
        "-12345678901234567890",
        "-12345678901234567890",
    ],
    [
        "12345678901234567890",
        "12345678901234567890",
        "12345678901234567890",
    ],
    ["0.", "0", "0"],
    ["-0.0", "0", "0"],
    ["10.0", "10", "10"],
    ["2.1", "2.1", "21/10"],
    ["-2.1", "-2.1", "-21/10"],
    ["1e9999", "1e+9999", HUGE],
    ["1e-9999", "1e-9999", TINY],
    [E, "2.71828", E_EXACT],
    // Issue 16176.
    ["0e9999999999", "0", "0"],
    // Issue 20228.
    ["-6e-1886451601", "0", "0"],
    ["0i", "(0 + 0i)", "(0 + 0i)"],
    ["-0i", "(0 + 0i)", "(0 + 0i)"],
    ["10i", "(0 + 10i)", "(0 + 10i)"],
    ["-10i", "(0 + -10i)", "(0 + -10i)"],
];

/// Checks the two texts of the value that `input` stands for.
fn check(input: &str, short: &str, exact: &str) {
    let x = val(input);
    assert_eq!(x.to_string(), short, "{input}: short");
    assert_eq!(x.exact_string(), exact, "{input}: exact");
}

#[test]
fn values_have_the_texts_of_the_table() {
    for &[input, short, exact] in ROWS {
        check(input, short, exact);
    }
    let huge = format!("(0 + {HUGE}i)");
    check("1e9999i", "(0 + 1e+9999i)", &huge);
}

#[test]
fn a_long_string_is_cut_in_its_short_text() {
    let xxx = "x".repeat(68);
    let fits = format!("\"{xxx}xx\"");
    check(&fits, &fits, &fits);
    let cut = format!("\"{xxx}...");
    let longer = format!("\"{xxx}xxx\"");
    check(&longer, &cut, &longer);
    let longest = format!("\"{xxx}{xxx}xxx\"");
    check(&longest, &cut, &longest);
    // Issue 14262: the cut is at a character, not at a byte.
    let (_, rest) = UPSTREAM.split_once("var issue14262 = `").unwrap();
    let (text, _) = rest.split_once('`').unwrap();
    let (_, rest) = UPSTREAM.split_once("{issue14262, `").unwrap();
    let (short, _) = rest.split_once('`').unwrap();
    assert_eq!(short.chars().count(), 72);
    // `val` turns `_` into a space, and the text has none.
    check(text, short, text);
}

#[test]
fn a_string_knows_its_length() {
    let add = |x: &Value, y: &Value| binary_op(x, Token::Add, y).unwrap();
    let rows = [
        (make_unknown(), 0),
        (val(r#""""#), 0),
        (val(r#""foo""#), 3),
        (val("\"世界\""), 6),
        (add(&val(r#""foo""#), &val(r#""bar""#)), 6),
        (add(&val("\"世界\""), &val(r#""!""#)), 7),
        (add(&val(r#""a""#), &add(&val(r#""b""#), &val(r#""c""#))), 3),
    ];
    for (x, want) in rows {
        assert_eq!(string_len(&x), Ok(want), "{x}");
    }
}

/// `size` copies of a string of a hundred bytes, added one at a time.
fn chain(size: usize) -> Value {
    let x = make_string("x".repeat(100).as_bytes());
    let mut y = x.clone();
    for _ in 1..size {
        y = binary_op(&y, Token::Add, &x).unwrap();
    }
    y
}

#[test]
fn a_long_chain_of_concatenations_is_joined_once() {
    // The sizes of upstream's benchmark, and one that is deeper than a
    // stack: neither joining nor letting go may call itself per link.
    for size in [1, 4, 16, 64, 256, 1024, 4096, 16_384, 65_536, 1_000_000] {
        let y = chain(size);
        assert_eq!(string_len(&y), Ok(size * 100));
        let bytes = string_val(&y).unwrap();
        assert_eq!(bytes.len(), size * 100);
        assert!(bytes.iter().all(|&byte| byte == b'x'));
        // Joined once, the value hands out the same bytes again.
        assert!(std::sync::Arc::ptr_eq(&bytes, &string_val(&y).unwrap()));
    }
}

#[test]
fn a_chain_nested_to_the_right_is_let_go_link_by_link() {
    let x = make_string(b"x");
    let mut y = x.clone();
    for _ in 1..1_000_000 {
        y = binary_op(&x, Token::Add, &y).unwrap();
    }
    assert_eq!(string_len(&y), Ok(1_000_000));
    // Never read: the chain is dropped as it is, a million links deep
    // on its right side.
    drop(y);
}

#[test]
fn concatenations_keep_the_order_of_their_sides() {
    let part = |text: &str| make_string(text.as_bytes());
    let add = |x: &Value, y: &Value| binary_op(x, Token::Add, y).unwrap();
    // ((a + b) + (c + (d + e))) + (a + b), with a side used twice.
    let ab = add(&part("a"), &part("b"));
    let cde = add(&part("c"), &add(&part("d"), &part("e")));
    let whole = add(&add(&ab, &cde), &ab);
    assert_eq!(&*string_val(&whole).unwrap(), b"abcdeab");
    assert_eq!(&*string_val(&ab).unwrap(), b"ab");
    assert_eq!(&*string_val(&cde).unwrap(), b"cde");
    assert_eq!(whole.to_string(), "\"abcdeab\"");
}
