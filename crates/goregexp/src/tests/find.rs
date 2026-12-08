//! Go's `findTests` table from `regexp/find_test.go`, checked through every
//! way of asking for a match.

use super::compile_each;
use crate::{Captures, Regex, Span};

/// One row: a pattern, a text, and the offsets of every match and its
/// groups, as Go's `FindAllSubmatchIndex` reports them. An offset of -1 is a
/// group that took no part.
struct Find {
    pattern: &'static str,
    text: &'static [u8],
    /// How many matches there are.
    count: usize,
    /// Their offsets, one match after another.
    offsets: &'static [i32],
}

const fn find(
    pattern: &'static str,
    text: &'static [u8],
    count: usize,
    offsets: &'static [i32],
) -> Find {
    Find {
        pattern,
        text,
        count,
        offsets,
    }
}

impl Find {
    /// The expected groups of each match.
    fn matches(&self) -> Vec<Vec<Option<Span>>> {
        let width = self.offsets.len().checked_div(self.count).unwrap_or(0);
        let offset = |value: &i32| usize::try_from(*value).ok();
        let group = |pair: &[i32]| {
            let (start, end) = (
                pair.first().and_then(offset)?,
                pair.get(1).and_then(offset)?,
            );
            Some(Span { start, end })
        };
        let groups = |found: &[i32]| found.chunks(2).map(group).collect();
        self.offsets.chunks(width.max(1)).map(groups).collect()
    }
}

fn groups(captures: &Captures) -> Vec<Option<Span>> {
    (0..captures.len())
        .map(|group| captures.get(group))
        .collect()
}

const FINDS: [Find; 88] = [
    find("", b"", 1, &[0, 0]),
    find("^abcdefg", b"abcdefg", 1, &[0, 7]),
    find("a+", b"baaab", 1, &[1, 4]),
    find("a", b"bababaab", 4, &[1, 2, 3, 4, 5, 6, 6, 7]),
    find("abcd..", b"abcdef", 1, &[0, 6]),
    find("a", b"a", 1, &[0, 1]),
    find("x", b"y", 0, &[]),
    find("b", b"abc", 1, &[1, 2]),
    find(".", b"a", 1, &[0, 1]),
    find(".*", b"abcdef", 1, &[0, 6]),
    find("^", b"abcde", 1, &[0, 0]),
    find("$", b"abcde", 1, &[5, 5]),
    find("^abcd$", b"abcd", 1, &[0, 4]),
    find("^bcd'", b"abcdef", 0, &[]),
    find("^abcd$", b"abcde", 0, &[]),
    find("a+", b"baaab", 1, &[1, 4]),
    find("a*", b"baaab", 3, &[0, 0, 1, 4, 5, 5]),
    find("[a-z]+", b"abcd", 1, &[0, 4]),
    find("[^a-z]+", b"ab1234cd", 1, &[2, 6]),
    find("[a\\-\\]z]+", b"az]-bcz", 2, &[0, 4, 6, 7]),
    find("[^\\n]+", b"abcd\n", 1, &[0, 4]),
    find("[日本語]+", "日本語日本語".as_bytes(), 1, &[0, 18]),
    find("日本語+", "日本語".as_bytes(), 1, &[0, 9]),
    find("日本語+", "日本語語語語".as_bytes(), 1, &[0, 18]),
    find("()", b"", 1, &[0, 0, 0, 0]),
    find("(a)", b"a", 1, &[0, 1, 0, 1]),
    find("(.)(.)", "日a".as_bytes(), 1, &[0, 4, 0, 3, 3, 4]),
    find("(.*)", b"", 1, &[0, 0, 0, 0]),
    find("(.*)", b"abcd", 1, &[0, 4, 0, 4]),
    find("(..)(..)", b"abcd", 1, &[0, 4, 0, 2, 2, 4]),
    find("(([^xyz]*)(d))", b"abcd", 1, &[0, 4, 0, 4, 0, 3, 3, 4]),
    find("((a|b|c)*(d))", b"abcd", 1, &[0, 4, 0, 4, 2, 3, 3, 4]),
    find(
        "(((a|b|c)*)(d))",
        b"abcd",
        1,
        &[0, 4, 0, 4, 0, 3, 2, 3, 3, 4],
    ),
    find("\\a\\f\\n\\r\\t\\v", b"\x07\x0c\n\x0d\t\x0b", 1, &[0, 6]),
    find("[\\a\\f\\n\\r\\t\\v]+", b"\x07\x0c\n\x0d\t\x0b", 1, &[0, 6]),
    find("a*(|(b))c*", b"aacc", 1, &[0, 4, 2, 2, -1, -1]),
    find("(.*).*", b"ab", 1, &[0, 2, 0, 2]),
    find("[.]", b".", 1, &[0, 1]),
    find("/$", b"/abc/", 1, &[4, 5]),
    find("/$", b"/abc", 0, &[]),
    find(".", b"abc", 3, &[0, 1, 1, 2, 2, 3]),
    find("(.)", b"abc", 3, &[0, 1, 0, 1, 1, 2, 1, 2, 2, 3, 2, 3]),
    find(".(.)", b"abcd", 2, &[0, 2, 1, 2, 2, 4, 3, 4]),
    find("ab*", b"abbaab", 3, &[0, 3, 3, 4, 4, 6]),
    find("a(b*)", b"abbaab", 3, &[0, 3, 1, 3, 3, 4, 4, 4, 4, 6, 5, 6]),
    find("ab$", b"cab", 1, &[1, 3]),
    find("axxb$", b"axxcb", 0, &[]),
    find("data", b"daXY data", 1, &[5, 9]),
    find("da(.)a$", b"daXY data", 1, &[5, 9, 7, 8]),
    find("zx+", b"zzx", 1, &[1, 3]),
    find("ab$", b"abcab", 1, &[3, 5]),
    find("(aa)*$", b"a", 1, &[1, 1, -1, -1]),
    find("(?:.|(?:.a))", b"", 0, &[]),
    find("(?:A(?:A|a))", b"Aa", 1, &[0, 2]),
    find("(?:A|(?:A|a))", b"a", 1, &[0, 1]),
    find("(a){0}", b"", 1, &[0, 0, -1, -1]),
    find("(?-s)(?:(?:^).)", b"\n", 0, &[]),
    find("(?s)(?:(?:^).)", b"\n", 1, &[0, 1]),
    find("(?:(?:^).)", b"\n", 0, &[]),
    find("\\b", b"x", 2, &[0, 0, 1, 1]),
    find("\\b", b"xx", 2, &[0, 0, 2, 2]),
    find("\\b", b"x y", 4, &[0, 0, 1, 1, 2, 2, 3, 3]),
    find("\\b", b"xx yy", 4, &[0, 0, 2, 2, 3, 3, 5, 5]),
    find("\\B", b"x", 0, &[]),
    find("\\B", b"xx", 1, &[1, 1]),
    find("\\B", b"x y", 0, &[]),
    find("\\B", b"xx yy", 2, &[1, 1, 4, 4]),
    find("(|a)*", b"aa", 3, &[0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2]),
    find("0A|0[aA]", b"0a", 1, &[0, 2]),
    find("0[aA]|0A", b"0a", 1, &[0, 2]),
    find("[^\\S\\s]", b"abcd", 0, &[]),
    find("[^\\S[:space:]]", b"abcd", 0, &[]),
    find("[^\\D\\d]", b"abcd", 0, &[]),
    find("[^\\D[:digit:]]", b"abcd", 0, &[]),
    find("(?i)\\W", b"x", 0, &[]),
    find("(?i)\\W", b"k", 0, &[]),
    find("(?i)\\W", b"s", 0, &[]),
    find(
        "\\!\\\"\\#\\$\\%\\&\\'\\(\\)\\*\\+\\,\\-\\.\\/\\:\\;\\<\\=\\>\\?\\@\\[\\\\\\]\\^\\_\\{\\|\\}\\~",
        b"!\"#$%&'()*+,-./:;<=>?@[\\]^_{|}~",
        1,
        &[0, 31],
    ),
    find(
        "[\\!\\\"\\#\\$\\%\\&\\'\\(\\)\\*\\+\\,\\-\\.\\/\\:\\;\\<\\=\\>\\?\\@\\[\\\\\\]\\^\\_\\{\\|\\}\\~]+",
        b"!\"#$%&'()*+,-./:;<=>?@[\\]^_{|}~",
        1,
        &[0, 31],
    ),
    find("\\`", b"`", 1, &[0, 1]),
    find("[\\`]+", b"`", 1, &[0, 1]),
    find("\u{fffd}", b"\xff", 1, &[0, 1]),
    find("\u{fffd}", b"hello\xffworld", 1, &[5, 6]),
    find(".*", b"hello\xffworld", 1, &[0, 11]),
    find("\\x{fffd}", b"\xc2\x00", 1, &[0, 1]),
    find("[\u{fffd}]", b"\xff", 1, &[0, 1]),
    find("[\\x{fffd}]", b"\xc2\x00", 1, &[0, 1]),
    find(
        ".",
        b"qwertyuiopasdfghjklzxcvbnm1234567890",
        36,
        &[
            0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
            13, 14, 14, 15, 15, 16, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21, 21, 22, 22, 23, 23, 24,
            24, 25, 25, 26, 26, 27, 27, 28, 28, 29, 29, 30, 30, 31, 31, 32, 32, 33, 33, 34, 34, 35,
            35, 36,
        ],
    ),
];

/// Unicode classes, among them the patterns gopls finds doc links and the
/// hosts of URLs with. The offsets are what Go 1.27 reports.
const UNICODE: [Find; 11] = [
    find("\\pL+", "héllo wörld 42".as_bytes(), 2, &[0, 6, 7, 13]),
    find("\\p{Greek}+", "abc αβγ δ".as_bytes(), 2, &[4, 10, 11, 13]),
    find("(?i)\\p{Lu}+", b"12 abc DEF", 2, &[3, 6, 7, 10]),
    find("\\PL+", b"ab 12 cd", 1, &[2, 6]),
    find("[^\\pL\\s]+", b"ab 12, cd", 1, &[3, 6]),
    find(
        "\\[\\*?([\\pL_][\\pL_0-9]*(\\.[\\pL_][\\pL_0-9]*){0,2})]",
        "see [*bytes.Buffer] and [Ünï.Cödé.x] or [a.b.c.d]".as_bytes(),
        2,
        &[4, 19, 6, 18, 11, 18, 24, 40, 25, 39, 37, 39],
    ),
    find(
        "[\\p{L}\\p{M}\\p{N}](?:[\\p{L}\\p{M}\\p{N}\\-]*[\\p{L}\\p{M}\\p{N}])?",
        "go.dev exämple-site.org -x-".as_bytes(),
        5,
        &[0, 2, 3, 6, 7, 20, 21, 24, 26, 27],
    ),
    find(
        "\\p{Han}\\p{Hiragana}*",
        "日本語のテキスト".as_bytes(),
        3,
        &[0, 3, 3, 6, 6, 12],
    ),
    find("(?i)\\p{Ll}", "K\u{212a}".as_bytes(), 2, &[0, 1, 1, 4]),
    find("\\p{^Lu}\\P{^Lu}", b"aBcD", 2, &[0, 2, 2, 4]),
    find(
        "\\p{Nd}+|\\p{Sc}",
        "€42 ٤٢ $".as_bytes(),
        4,
        &[0, 3, 3, 5, 6, 10, 11, 12],
    ),
];

/// Every row with its pattern compiled, once for each choice of matcher.
fn compiled() -> impl Iterator<Item = (&'static Find, Regex)> {
    let each = |row: &'static Find| {
        compile_each(row.pattern)
            .into_iter()
            .map(move |regex| (row, regex))
    };
    FINDS.iter().chain(&UNICODE).flat_map(each)
}

#[test]
fn the_first_match_is_the_one_go_finds() {
    for (row, regex) in compiled() {
        let want = row.matches();
        let first = want.first();
        let whole = first.and_then(|found| found.first().copied().flatten());
        let name = format!(
            "{:?} in {:?}",
            row.pattern,
            row.text.escape_ascii().to_string()
        );
        assert_eq!(regex.as_str(), row.pattern, "pattern text of {name}");
        assert_eq!(
            regex.is_match(row.text),
            first.is_some(),
            "is_match of {name}"
        );
        assert_eq!(regex.find(row.text), whole, "find of {name}");
        let captures = regex.captures(row.text).map(|found| groups(&found));
        assert_eq!(captures.as_ref(), first, "captures of {name}");
    }
}

#[test]
fn every_match_is_the_one_go_finds() {
    for (row, regex) in compiled() {
        let want = row.matches();
        let name = format!(
            "{:?} in {:?}",
            row.pattern,
            row.text.escape_ascii().to_string()
        );
        let spans: Vec<Option<Span>> = regex.find_all(row.text).into_iter().map(Some).collect();
        let wholes: Vec<Option<Span>> = want
            .iter()
            .filter_map(|found| found.first().copied())
            .collect();
        assert_eq!(spans, wholes, "find_all of {name}");
        let all: Vec<_> = regex.captures_all(row.text).iter().map(groups).collect();
        assert_eq!(all, want, "captures_all of {name}");
    }
}

#[test]
fn threads_can_search_with_one_regex_at_once() {
    let regex = Regex::new(r"(\w+)@(\w+)\.com").unwrap();
    let text = b"mail bob@example.com or eve@corp.com today";
    let want = regex.captures_all(text);
    assert_eq!(want.len(), 2, "matches");
    let agrees = |regex: &Regex| (0..200).all(|_| regex.captures_all(text) == want);
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4).map(|_| scope.spawn(|| agrees(&regex))).collect();
        for thread in threads {
            assert!(thread.join().unwrap(), "in a thread");
        }
    });
    let copy = regex.clone();
    assert!(agrees(&copy) && agrees(&regex), "a clone and the original");
}
