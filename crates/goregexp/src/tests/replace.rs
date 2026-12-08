//! Replacement, quoting and group names, from Go's `regexp/all_test.go`.

use crate::{Regex, quote_meta};

/// One row of `replaceTests`: `input` with every match of `pattern`
/// replaced by `template` is `output`.
struct Replace {
    pattern: &'static str,
    template: &'static str,
    input: &'static str,
    output: &'static str,
}

const fn replace(
    pattern: &'static str,
    template: &'static str,
    input: &'static str,
    output: &'static str,
) -> Replace {
    Replace {
        pattern,
        template,
        input,
        output,
    }
}

/// One row of `subexpCases`: how many groups a pattern has and their names.
struct Subexp {
    pattern: &'static str,
    count: usize,
    names: &'static [&'static str],
}

const fn subexp(pattern: &'static str, count: usize, names: &'static [&'static str]) -> Subexp {
    Subexp {
        pattern,
        count,
        names,
    }
}

const REPLACES: [Replace; 72] = [
    replace("", "", "", ""),
    replace("", "x", "", "x"),
    replace("", "", "abc", "abc"),
    replace("", "x", "abc", "xaxbxcx"),
    replace("b", "", "", ""),
    replace("b", "x", "", ""),
    replace("b", "", "abc", "ac"),
    replace("b", "x", "abc", "axc"),
    replace("y", "", "", ""),
    replace("y", "x", "", ""),
    replace("y", "", "abc", "abc"),
    replace("y", "x", "abc", "abc"),
    replace("[a-c]*", "x", "日", "x日x"),
    replace("[^日]", "x", "abc日def", "xxx日xxx"),
    replace("^[a-c]*", "x", "abcdabc", "xdabc"),
    replace("[a-c]*$", "x", "abcdabc", "abcdx"),
    replace("^[a-c]*$", "x", "abcdabc", "abcdabc"),
    replace("^[a-c]*", "x", "abc", "x"),
    replace("[a-c]*$", "x", "abc", "x"),
    replace("^[a-c]*$", "x", "abc", "x"),
    replace("^[a-c]*", "x", "dabce", "xdabce"),
    replace("[a-c]*$", "x", "dabce", "dabcex"),
    replace("^[a-c]*$", "x", "dabce", "dabce"),
    replace("^[a-c]*", "x", "", "x"),
    replace("[a-c]*$", "x", "", "x"),
    replace("^[a-c]*$", "x", "", "x"),
    replace("^[a-c]+", "x", "abcdabc", "xdabc"),
    replace("[a-c]+$", "x", "abcdabc", "abcdx"),
    replace("^[a-c]+$", "x", "abcdabc", "abcdabc"),
    replace("^[a-c]+", "x", "abc", "x"),
    replace("[a-c]+$", "x", "abc", "x"),
    replace("^[a-c]+$", "x", "abc", "x"),
    replace("^[a-c]+", "x", "dabce", "dabce"),
    replace("[a-c]+$", "x", "dabce", "dabce"),
    replace("^[a-c]+$", "x", "dabce", "dabce"),
    replace("^[a-c]+", "x", "", ""),
    replace("[a-c]+$", "x", "", ""),
    replace("^[a-c]+$", "x", "", ""),
    replace("abc", "def", "abcdefg", "defdefg"),
    replace("bc", "BC", "abcbcdcdedef", "aBCBCdcdedef"),
    replace("abc", "", "abcdabc", "d"),
    replace("x", "xXx", "xxxXxxx", "xXxxXxxXxXxXxxXxxXx"),
    replace("abc", "d", "", ""),
    replace("abc", "d", "abc", "d"),
    replace(".+", "x", "abc", "x"),
    replace("[a-c]*", "x", "def", "xdxexfx"),
    replace("[a-c]+", "x", "abcbcdcdedef", "xdxdedef"),
    replace("[a-c]*", "x", "abcbcdcdedef", "xdxdxexdxexfx"),
    replace("a+", "($0)", "banana", "b(a)n(a)n(a)"),
    replace("a+", "(${0})", "banana", "b(a)n(a)n(a)"),
    replace("a+", "(${0})$0", "banana", "b(a)an(a)an(a)a"),
    replace("a+", "(${0})$0", "banana", "b(a)an(a)an(a)a"),
    replace(
        "hello, (.+)",
        "goodbye, ${1}",
        "hello, world",
        "goodbye, world",
    ),
    replace("hello, (.+)", "goodbye, $1x", "hello, world", "goodbye, "),
    replace(
        "hello, (.+)",
        "goodbye, ${1}x",
        "hello, world",
        "goodbye, worldx",
    ),
    replace(
        "hello, (.+)",
        "<$0><$1><$2><$3>",
        "hello, world",
        "<hello, world><world><><>",
    ),
    replace(
        "hello, (?P<noun>.+)",
        "goodbye, $noun!",
        "hello, world",
        "goodbye, world!",
    ),
    replace(
        "hello, (?P<noun>.+)",
        "goodbye, ${noun}",
        "hello, world",
        "goodbye, world",
    ),
    replace("(?P<x>hi)|(?P<x>bye)", "$x$x$x", "hi", "hihihi"),
    replace("(?P<x>hi)|(?P<x>bye)", "$x$x$x", "bye", "byebyebye"),
    replace("(?P<x>hi)|(?P<x>bye)", "$xyz", "hi", ""),
    replace("(?P<x>hi)|(?P<x>bye)", "${x}yz", "hi", "hiyz"),
    replace("(?P<x>hi)|(?P<x>bye)", "hello $$x", "hi", "hello $x"),
    replace("a+", "${oops", "aaa", "${oops"),
    replace("a+", "$$", "aaa", "$"),
    replace("a+", "$", "aaa", "$"),
    replace("(x)?", "$1", "123", "123"),
    replace("abc", "$1", "123", "123"),
    replace("(a)(b){0}(c)", ".$1|$3.", "xacxacx", "x.a|c.x.a|c.x"),
    replace("(a)(((b))){0}c", ".$1.", "xacxacx", "x.a.x.a.x"),
    replace(
        "((a(b){0}){3}){5}(h)",
        "y caramb$2",
        "say aaaaaaaaaaaaaaaah",
        "say ay caramba",
    ),
    replace(
        "((a(b){0}){3}){5}h",
        "y caramb$2",
        "say aaaaaaaaaaaaaaaah",
        "say ay caramba",
    ),
];

/// `metaTests`: a text and its quoted form.
const QUOTES: [[&str; 2]; 6] = [
    ["", ""],
    ["foo", "foo"],
    ["日本語+", "日本語\\+"],
    ["foo\\.\\$", "foo\\\\\\.\\\\\\$"],
    ["foo.\\$", "foo\\.\\\\\\$"],
    [
        "!@#$%^&*()_+-=[{]}\\|,<.>/?~",
        "!@#\\$%\\^&\\*\\(\\)_\\+-=\\[\\{\\]\\}\\\\\\|,<\\.>/\\?~",
    ],
];

const SUBEXPS: [Subexp; 11] = [
    subexp("", 0, &[]),
    subexp(".*", 0, &[]),
    subexp("abba", 0, &[]),
    subexp("ab(b)a", 1, &["", ""]),
    subexp("ab(.*)a", 1, &["", ""]),
    subexp("(.*)ab(.*)a", 2, &["", "", ""]),
    subexp("(.*)(ab)(.*)a", 3, &["", "", "", ""]),
    subexp("(.*)((a)b)(.*)a", 4, &["", "", "", "", ""]),
    subexp("(.*)(\\(ab)(.*)a", 3, &["", "", "", ""]),
    subexp("(.*)(\\(a\\)b)(.*)a", 3, &["", "", "", ""]),
    subexp(
        "(?P<foo>.*)(?P<bar>(a)b)(?P<foo>.*)a",
        4,
        &["", "foo", "bar", "", "foo"],
    ),
];

#[test]
fn replacing_gives_what_go_gives() {
    for row in &REPLACES {
        let regex = Regex::new(row.pattern).unwrap();
        let output = regex.replace_all(row.input, row.template);
        let name = format!("{:?} -> {:?} in {:?}", row.pattern, row.template, row.input);
        assert_eq!(output, row.output, "{name}");
    }
}

#[test]
fn quoting_escapes_what_go_escapes() {
    for [text, quoted] in QUOTES {
        assert_eq!(quote_meta(text), quoted, "{text:?}");
        let regex = Regex::new(&quote_meta(text)).unwrap();
        let whole = regex
            .find(text.as_bytes())
            .map(|found| (found.start, found.end));
        assert_eq!(whole, Some((0, text.len())), "{text:?} matches itself");
    }
}

#[test]
fn groups_are_counted_and_named_as_in_go() {
    for row in &SUBEXPS {
        let regex = Regex::new(row.pattern).unwrap();
        assert_eq!(regex.capture_count(), row.count, "{:?}", row.pattern);
        let names: &[&str] = if row.names.is_empty() {
            &[""]
        } else {
            row.names
        };
        assert_eq!(regex.capture_names(), names, "{:?}", row.pattern);
    }
}

#[test]
fn templates_follow_the_rules_of_expand() {
    let regex = Regex::new(r"(?P<first>\w+) (?P<1x>\w+)").unwrap();
    let rows = [
        ("$first", "ab"),
        ("${first}x", "abx"),
        ("$firstx", ""),
        ("$1x", "cd"),
        ("${1}x", "abx"),
        ("$2$1", "cdab"),
        ("$0", "ab cd"),
        ("$$1", "$1"),
        ("$", "$"),
        ("${first", "${first"),
        ("${}", "${}"),
        ("$01", ""),
        ("$3", ""),
        ("$é$1", "ab"),
        ("a$-b", "a$-b"),
    ];
    for (template, want) in rows {
        assert_eq!(regex.replace_all("ab cd", template), want, "{template:?}");
    }
}
