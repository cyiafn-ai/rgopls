//! The crate against what `tools/gofixtures` records of Go's `go/printer`
//! and `go/format`.

mod ported;

use std::borrow::Cow;
use std::path::Path;
use std::time::Duration;

use gosyntax::literal::quote_bytes;
use gosyntax::parser::{Mode as ParseMode, parse_file};

use crate::sort::sort_by;
use crate::{Config, Mode, Source, print_file, source};

/// Go's answers for the files and texts of its own tests, for the texts
/// that the recorder lists, and for 300 random texts.
const SEEDS: &[u8] = include_bytes!("seeds.tsv");

/// The copy of Go's tests, which the paths of the seeds are in.
const THIRD_PARTY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/go/src");

/// What a `print` header asks for: the file of `src` printed with the
/// mode, the tab width and the indentation that `numbers` gives.
fn print(numbers: &str, src: &[u8]) -> Option<Vec<u8>> {
    let mut numbers = numbers.split(' ').map(str::parse::<u32>);
    let mode = numbers.next()?.ok()?;
    let tabwidth = usize::try_from(numbers.next()?.ok()?).ok()?;
    let indent = isize::try_from(numbers.next()?.ok()?).ok()?;
    // A text with syntax errors has a tree too.
    let parsed = parse_file(src, ParseMode::PARSE_COMMENTS);
    let config = Config {
        mode: Mode::from_bits(mode),
        tabwidth,
        indent,
    };
    let source = Source {
        src,
        tree: &parsed.tree,
        lines: &parsed.lines,
    };
    print_file(config, source).ok()
}

/// What a `sort` header asks for: the numbers of `text` in the order
/// that Go's sort leaves them in when it compares them without their
/// last digit.
fn sorted(text: &[u8]) -> String {
    let text = str::from_utf8(text).unwrap_or_default();
    let mut numbers: Vec<u32> = text
        .split_ascii_whitespace()
        .map(|number| number.parse().unwrap())
        .collect();
    sort_by(&mut numbers, |a, b| a / 10 < b / 10);
    let numbers: Vec<String> = numbers.iter().map(u32::to_string).collect();
    numbers.join(" ")
}

/// The answer for the input of a record: a header, and a text after a
/// line feed or the path of its file after ` @`.
fn answer(input: &[u8]) -> String {
    let end = input.iter().position(|&byte| byte == b'\n');
    let (header, text) = input.split_at(end.unwrap_or(input.len()));
    let header = str::from_utf8(header).unwrap_or_default();
    if header == "sort" {
        return quote_bytes(sorted(text).as_bytes());
    }
    let path = header.split_once(" @");
    let header = path.map_or(header, |(header, _)| header);
    let src = path.map_or_else(
        || Cow::Borrowed(text.get(1..).unwrap_or_default()),
        |(_, path)| Cow::Owned(std::fs::read(Path::new(THIRD_PARTY).join(path)).unwrap()),
    );
    let out = header
        .strip_prefix("print ")
        .map_or_else(|| source(&src).ok(), |numbers| print(numbers, &src));
    let text = out.map_or_else(|| "error".to_owned(), |out| quote_bytes(&out));
    if path.is_some() {
        recorded::shorten(text)
    } else {
        text
    }
}

/// How long a test waits for the crate. Each one takes a second at
/// most, and a wrong loop in the sort, the import sorter or the printer
/// may never end.
const LIMIT: Duration = Duration::from_secs(30);

/// What `work` returns. The work runs on a thread of its own, so that
/// work that never ends fails the test instead of holding the gate.
pub fn limited<T, F>(work: F) -> T
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    recorded::within(LIMIT, work).expect("the work ends within the limit")
}

#[test]
fn the_seeds_come_out_as_go_formats_them() {
    let compared = limited(|| recorded::compare(SEEDS, answer));
    assert_eq!(compared, Ok(2940));
}

#[test]
fn fixtures_agree_with_go() {
    let count = recorded::compare_file("GOFMT_FIXTURES", answer).unwrap();
    assert!(count.is_none_or(|count| count >= 8_000), "{count:?}");
}
