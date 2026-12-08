//! Which patterns compile and which do not, from Go's `regexp/all_test.go`
//! and `regexp/syntax/parse_test.go`, with the message Go 1.27 gives for
//! each one it rejects.

use crate::{Code, Regex};

/// A pattern Go rejects and its message, without the leading
/// `error parsing regexp: `.
struct Bad {
    pattern: &'static str,
    message: &'static str,
}

const fn bad(pattern: &'static str, message: &'static str) -> Bad {
    Bad { pattern, message }
}

/// `goodRe`, `onlyPerl` and every pattern of the parse tables that
/// `regexp.Compile` accepts.
const GOOD: [&str; 153] = [
    "",
    ".",
    "^.$",
    "a",
    "a*",
    "a+",
    "a?",
    "a|b",
    "a*|b*",
    "(a*|b)(c*|d)",
    "[a-z]",
    "[a-abc-c\\-\\]\\[]",
    "[a-z]+",
    "[abc]",
    "[^1234]",
    "[^\\n]",
    "\\!\\\\",
    "[a-b-c]",
    "\\Qabc\\E",
    "\\Q*+?{[\\E",
    "\\Q\\\\E",
    "\\Q\\\\\\E",
    "\\Q\\\\\\\\E",
    "\\Q\\\\\\\\\\E",
    "(?:a)",
    "(?P<name>a)",
    "a.",
    "a.b",
    "ab",
    "a.b.c",
    "abc",
    "a|^",
    "(a)",
    "(a)|b",
    "a{2}",
    "a{2,3}",
    "a{2,}",
    "a*?",
    "a+?",
    "a??",
    "a{2}?",
    "a{2,3}?",
    "a{2,}?",
    "x{1001",
    "x{9876543210",
    "x{9876543210,",
    "x{2,1",
    "x{1,9876543210",
    "|",
    "|x|",
    "^",
    "$",
    "\\|",
    "\\(",
    "\\)",
    "\\*",
    "\\+",
    "\\?",
    "{",
    "}",
    "\\.",
    "\\^",
    "\\$",
    "\\\\",
    "[ace]",
    "[a]",
    "\\-",
    "-",
    "\\_",
    "abc|def",
    "abc|def|ghi",
    "[[:lower:]]",
    "[^[:lower:]]",
    "[[:^lower:]]",
    "(?i)[[:lower:]]",
    "(?i)[a-z]",
    "(?i)[^[:lower:]]",
    "(?i)[[:^lower:]]",
    "\\d",
    "\\D",
    "\\s",
    "\\S",
    "\\w",
    "\\W",
    "(?i)\\w",
    "(?i)\\W",
    "[^\\\\]",
    "[\\012-\\234]\\141",
    "[\\x{41}-\\x7a]\\x61",
    "a{,2}",
    "\\.\\^\\$\\\\",
    "[a-zABC]",
    "[^a]",
    "[α-ε☺]",
    "a*{",
    "(?:ab)*",
    "(ab)*",
    "ab|cd",
    "a(b|c)d",
    "(?:ab)(?:cd)",
    "(?:a+b+)(?:c+d+)",
    "(?:a+|b+)|(?:c+|d+)",
    "(?:a|b)|(?:c|d)",
    "a|.",
    ".|a",
    "(?:[abc]|A|Z|hello|world)",
    "(?:[abc]|A|Z)",
    "\\Q+|*?{[\\E",
    "\\Q+\\E+",
    "\\Qab\\E+",
    "(?m)^",
    "(?m)$",
    "(?-m)^",
    "(?-m)$",
    "(?m)\\A",
    "(?m)\\z",
    "(?-m)\\A",
    "(?-m)\\z",
    "(?<name>a)",
    "[Aa]",
    "[\\x{100}\\x{101}]",
    "[Δδ]",
    "abcde",
    "[Aa][Bb]cd",
    "abc|abd|aef|bcx|bcy",
    "ax+y|ax+z|ay+w",
    "(?:.)",
    "(?:x|(?:xa))",
    "(?:.|(?:.a))",
    "(?:A(?:A|a))",
    "(?:A|a)",
    "A|(?:A|a)",
    "(?s).",
    "(?-s).",
    "(?:(?:^).)",
    "(?-s)(?:(?:^).)",
    "[\\s\\S]a",
    "abc|abd",
    "a(?:b)c|abd",
    "abc|x|abd",
    "(?i)abc|ABD",
    "[ab]c|[ab]d",
    ".c|.d",
    "x{2}|x{2}[0-9]",
    "x{2}y|x{2}[0-9]y",
    "a.*?c|a.*?b",
    "((((((((((x{2}){2}){2}){2}){2}){2}){2}){2}){2}))",
    "((((((((((x{1}){2}){2}){2}){2}){2}){2}){2}){2}){2})",
    "AbCdE",
    "A[F-g]",
    "[[:upper:]]",
    "\n",
    "[a\\n]",
];

/// The patterns of the same tables that use `\p` or `\P`. Go accepts them.
const UNICODE_CLASSES: [&str; 22] = [
    "\\p{Braille}",
    "\\P{Braille}",
    "\\p{^Braille}",
    "\\P{^Braille}",
    "\\pZ",
    "[\\p{Braille}]",
    "[\\P{Braille}]",
    "[\\p{^Braille}]",
    "[\\P{^Braille}]",
    "[\\pZ]",
    "\\p{Lu}",
    "\\p{Uppercase_Letter}",
    "\\p{upper case-let ter}",
    "\\p{__upper case-let ter}",
    "\\p{Canadian_Aboriginal}",
    "[\\p{Lu}]",
    "(?i)[\\p{Lu}]",
    "\\p{Any}",
    "\\p{^Any}",
    "(?i)\\p{ascii}",
    "\\p{Assigned}",
    "\\p{^Assigned}",
];

/// `badRe`, `invalidRegexps` and `onlyPOSIX`, without the four rows that
/// are not UTF-8, which a `&str` cannot hold.
const BAD: [Bad; 51] = [
    bad("*", "missing argument to repetition operator: `*`"),
    bad("+", "missing argument to repetition operator: `+`"),
    bad("?", "missing argument to repetition operator: `?`"),
    bad("(abc", "missing closing ): `(abc`"),
    bad("abc)", "unexpected ): `abc)`"),
    bad("x[a-z", "missing closing ]: `[a-z`"),
    bad("[z-a]", "invalid character class range: `z-a`"),
    bad("abc\\", "trailing backslash at end of expression: ``"),
    bad("a**", "invalid nested repetition operator: `**`"),
    bad("a*+", "invalid nested repetition operator: `*+`"),
    bad("\\x", "invalid escape sequence: `\\x`"),
    bad("(", "missing closing ): `(`"),
    bad(")", "unexpected ): `)`"),
    bad("(a", "missing closing ): `(a`"),
    bad("a)", "unexpected ): `a)`"),
    bad("(a))", "unexpected ): `(a))`"),
    bad("(a|b|", "missing closing ): `(a|b|`"),
    bad("a|b|)", "unexpected ): `a|b|)`"),
    bad("(a|b|))", "unexpected ): `(a|b|))`"),
    bad("(a|b", "missing closing ): `(a|b`"),
    bad("a|b)", "unexpected ): `a|b)`"),
    bad("(a|b))", "unexpected ): `(a|b))`"),
    bad("[a-z", "missing closing ]: `[a-z`"),
    bad("([a-z)", "missing closing ]: `[a-z)`"),
    bad("[a-z)", "missing closing ]: `[a-z)`"),
    bad("([a-z]))", "unexpected ): `([a-z]))`"),
    bad("x{1001}", "invalid repeat count: `{1001}`"),
    bad("x{9876543210}", "invalid repeat count: `{9876543210}`"),
    bad("x{2,1}", "invalid repeat count: `{2,1}`"),
    bad("x{1,9876543210}", "invalid repeat count: `{1,9876543210}`"),
    bad("(?P<name>a", "missing closing ): `(?P<name>a`"),
    bad("(?P<name>", "missing closing ): `(?P<name>`"),
    bad("(?P<name", "invalid named capture: `(?P<name`"),
    bad("(?P<x y>a)", "invalid named capture: `(?P<x y>`"),
    bad("(?P<>a)", "invalid named capture: `(?P<>`"),
    bad("(?<name>a", "missing closing ): `(?<name>a`"),
    bad("(?<name>", "missing closing ): `(?<name>`"),
    bad("(?<name", "invalid named capture: `(?<name`"),
    bad("(?<x y>a)", "invalid named capture: `(?<x y>`"),
    bad("(?<>a)", "invalid named capture: `(?<>`"),
    bad("[a-Z]", "invalid character class range: `a-Z`"),
    bad("(?i)[a-Z]", "invalid character class range: `a-Z`"),
    bad("\\Q\\E*", "missing argument to repetition operator: `*`"),
    bad("a{100000}", "invalid repeat count: `{100000}`"),
    bad("a{100000,}", "invalid repeat count: `{100000,}`"),
    bad(
        "((((((((((x{2}){2}){2}){2}){2}){2}){2}){2}){2}){2})",
        "invalid repeat count: `{2}`",
    ),
    bad("a++", "invalid nested repetition operator: `++`"),
    bad("a?*", "invalid nested repetition operator: `?*`"),
    bad("a+*", "invalid nested repetition operator: `+*`"),
    bad("a{1}*", "invalid nested repetition operator: `{1}*`"),
    bad(
        ".{1}{2}.{3}",
        "invalid nested repetition operator: `{1}{2}`",
    ),
];

#[test]
fn patterns_go_accepts_compile() {
    for pattern in GOOD {
        let compiled = Regex::new(pattern);
        assert!(compiled.is_ok(), "{pattern:?}: {compiled:?}");
    }
}

#[test]
fn unicode_classes_are_refused_by_name() {
    for pattern in UNICODE_CLASSES {
        let code = Regex::new(pattern).map_err(|error| error.code).err();
        assert_eq!(code, Some(Code::UnsupportedUnicodeClass), "{pattern:?}");
    }
    let message = Regex::new(r"a\p{Greek}+").unwrap_err().to_string();
    let want = r"error parsing regexp: unsupported Unicode character class: `\p{Greek}`";
    assert_eq!(message, want, "message");
}

#[test]
fn patterns_go_rejects_fail_with_its_message() {
    for row in &BAD {
        let message = Regex::new(row.pattern)
            .map_err(|error| error.to_string())
            .err();
        let want = format!("error parsing regexp: {}", row.message);
        assert_eq!(message, Some(want), "{:?}", row.pattern);
    }
}

#[test]
fn nesting_and_size_have_the_limits_of_go() {
    let nested =
        |open: &str, close: &str, depth| [open.repeat(depth), close.repeat(depth)].concat();
    let code = |pattern: &str| Regex::new(pattern).map_err(|error| error.code).err();
    assert_eq!(code(&nested("(", ")", 999)), None, "999 groups");
    assert_eq!(code(&nested("(?:", ")*", 999)), None, "999 stars");
    assert_eq!(
        code(&format!("({})", "|".repeat(12345))),
        None,
        "many branches"
    );
    assert_eq!(
        code(&nested("(", ")", 1000)),
        Some(Code::NestingDepth),
        "1000 groups"
    );
    assert_eq!(
        code(&nested("(?:", ")*", 1000)),
        Some(Code::NestingDepth),
        "1000 stars"
    );
    let long = format!("({}){{1000}}", "(xx?)".repeat(1000));
    assert_eq!(code(&long), Some(Code::Large), "a long group repeated");
    assert_eq!(
        code(&"(xx?){1000}".repeat(1000)),
        Some(Code::Large),
        "many repeats"
    );
}
