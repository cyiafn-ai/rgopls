//! Unicode classes such as `\pL` and `\p{Greek}`: the rows of Go's
//! `regexp/syntax/parse_test.go` that use one, with the class Go parses
//! each to, and the patterns Go 1.27 rejects, with its messages.

use super::syntax::{Bad, bad};
use crate::ast::Node;
use crate::parse::parse;
use crate::{Code, Regex};

/// A pattern that is one class, and the ranges of the class.
struct Parsed {
    pattern: &'static str,
    ranges: &'static [[u32; 2]],
}

const fn parsed(pattern: &'static str, ranges: &'static [[u32; 2]]) -> Parsed {
    Parsed { pattern, ranges }
}

const BRAILLE: &[[u32; 2]] = &[[0x2800, 0x28ff]];
const NOT_BRAILLE: &[[u32; 2]] = &[[0, 0x27ff], [0x2900, 0x0010_ffff]];
const SEPARATORS: &[[u32; 2]] = &[
    [0x20, 0x20],
    [0xa0, 0xa0],
    [0x1680, 0x1680],
    [0x2000, 0x200a],
    [0x2028, 0x2029],
    [0x202f, 0x202f],
    [0x205f, 0x205f],
    [0x3000, 0x3000],
];

const PARSED: [Parsed; 13] = [
    parsed(r"\p{Braille}", BRAILLE),
    parsed(r"\P{Braille}", NOT_BRAILLE),
    parsed(r"\p{^Braille}", NOT_BRAILLE),
    parsed(r"\P{^Braille}", BRAILLE),
    parsed(r"\pZ", SEPARATORS),
    parsed(r"[\p{Braille}]", BRAILLE),
    parsed(r"[\P{Braille}]", NOT_BRAILLE),
    parsed(r"[\p{^Braille}]", NOT_BRAILLE),
    parsed(r"[\P{^Braille}]", BRAILLE),
    parsed(r"[\pZ]", SEPARATORS),
    parsed(r"\p{Any}", &[[0, 0x0010_ffff]]),
    parsed(r"\p{^Any}", &[]),
    parsed(
        r"(?i)\p{ascii}",
        &[[0, 0x7f], [0x17f, 0x17f], [0x212a, 0x212a]],
    ),
];

/// What Go answers for a name it does not know, a name that does not end
/// and a name that is missing.
const BAD: [Bad; 13] = [
    bad(r"\p{Foo}", r"invalid character class range: `\p{Foo}`"),
    bad(r"\p{", r"invalid character class range: `\p{`"),
    bad(r"\pX", r"invalid character class range: `\pX`"),
    bad(r"[\p{Foo}]", r"invalid character class range: `\p{Foo}`"),
    bad(r"\p", r"invalid character class range: `\p`"),
    bad(r"a\p{L", r"invalid character class range: `\p{L`"),
    bad(r"\P{^}", r"invalid character class range: `\P{^}`"),
    bad(r"\p{}", r"invalid character class range: `\p{}`"),
    bad(r"[a\p]", r"invalid character class range: `\p]`"),
    bad(r"\pé", r"invalid character class range: `\pé`"),
    bad(r"x\p{Greek", r"invalid character class range: `\p{Greek`"),
    bad(
        r"\p{IsGreek}b",
        r"invalid character class range: `\p{IsGreek}`",
    ),
    bad(
        r"\pL\pL\p{Nope}z",
        r"invalid character class range: `\p{Nope}`",
    ),
];

/// The ranges of the class that `pattern` parses to.
fn ranges(pattern: &str) -> Vec<[u32; 2]> {
    let Node::Class(class) = parse(pattern).unwrap().node else {
        panic!("{pattern:?} is not one class");
    };
    let pair = |range: &crate::class::Range| [range.low, range.high];
    class.ranges().iter().map(pair).collect()
}

/// The ranges of the characters that `accept` holds for.
fn ranges_of(accept: impl Fn(char) -> bool) -> Vec<[u32; 2]> {
    let mut ranges: Vec<[u32; 2]> = Vec::new();
    let accepted =
        (0..=u32::from(char::MAX)).filter(|&code| char::from_u32(code).is_some_and(&accept));
    for code in accepted {
        match ranges.last_mut() {
            Some([_, high]) if *high + 1 == code => *high = code,
            Some(_) | None => ranges.push([code, code]),
        }
    }
    ranges
}

#[test]
fn a_class_has_the_ranges_go_parses_it_to() {
    for row in &PARSED {
        assert_eq!(ranges(row.pattern), row.ranges, "{:?}", row.pattern);
    }
}

#[test]
fn a_category_has_the_characters_go_gives_it() {
    let upper = ranges_of(gounicode::is_upper);
    let names = [
        r"\p{Lu}",
        r"\p{Uppercase_Letter}",
        r"\p{upper case-let ter}",
        r"\p{__upper case-let ter}",
        r"[\p{Lu}]",
        r"\P{^Lu}",
    ];
    for pattern in names {
        assert!(ranges(pattern) == upper, "{pattern:?}");
    }
    let orbit = |ch: char| {
        std::iter::successors(Some(gounicode::simple_fold(ch)), move |&next| {
            (next != ch).then(|| gounicode::simple_fold(next))
        })
    };
    let folded = ranges_of(|ch| orbit(ch).any(gounicode::is_upper));
    assert!(ranges(r"(?i)[\p{Lu}]") == folded, "an upper case variant");
    assert!(folded.len() < upper.len(), "folding joins ranges");
    assert!(ranges(r"\p{^Assigned}") == ranges(r"\p{Cn}"), "unassigned");
    assert!(ranges(r"\p{Assigned}") == ranges(r"\P{Cn}"), "assigned");
    assert_eq!(ranges(r"\p{Canadian_Aboriginal}").len(), 3, "a script");
}

#[test]
fn cased_letters_do_not_fold_as_in_go() {
    // Go has no folding table for LC, so U+0345, which folds to a Greek
    // iota, is not a cased letter even when case is ignored.
    let cased = Regex::new(r"(?i)\p{LC}").unwrap();
    let letter = Regex::new(r"(?i)\p{L}").unwrap();
    assert!(!cased.is_match("\u{345}".as_bytes()), "LC");
    assert!(letter.is_match("\u{345}".as_bytes()), "L");
    assert!(cased.is_match(b"a") && cased.is_match("\u{1c5}".as_bytes()));
}

#[test]
fn a_class_go_does_not_have_fails_with_its_message() {
    BAD.iter().for_each(Bad::check);
}

#[test]
fn a_pattern_with_too_many_class_ranges_is_too_large() {
    // Go's own test: each `\pL` has 684 ranges, and 16,777,216 are allowed.
    let code = Regex::new(&r"\pL".repeat(27_000)).map_err(|error| error.code);
    assert_eq!(code.err(), Some(Code::Large));
}
