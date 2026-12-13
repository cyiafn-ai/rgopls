//! The crate against what `tools/gofixtures` records of Go's `go/printer`
//! and `go/format`.

mod ported;

use std::borrow::Cow;
use std::mem;
use std::path::Path;
use std::time::Duration;

use gosyntax::ast::{ExprId, Node, Pos, children};
use gosyntax::literal::quote_bytes;
use gosyntax::parser::{Mode as ParseMode, parse_file};

use crate::{Config, Mode, Source, TooDeep, print_bare, print_expr, print_file, source};

/// Go's answers for the files and texts of its own tests, for the texts
/// that the recorder lists, and for 300 random texts.
const SEEDS: &[u8] = include_bytes!("seeds.tsv");

/// The copy of Go's tests, which the paths of the seeds are in.
const THIRD_PARTY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/go/src");

/// What a `print` header asks for: the file of `src` printed with the
/// mode, the tab width and the indentation that `numbers` gives. A
/// `types` or a `bare` header asks for the types of its fields
/// instead, each printed by `alone`.
fn print(numbers: &str, src: &[u8], alone: Option<Alone>) -> Option<Vec<u8>> {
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
    alone.map_or_else(
        || print_file(config, source).ok(),
        |alone| Some(field_types(config, source, alone)),
    )
}

/// What prints one expression alone: [`print_expr`] for a `types`
/// header, [`print_bare`] for a `bare` one.
type Alone = fn(Config, Source<'_>, ExprId) -> Result<Vec<u8>, TooDeep>;

/// The start of a header, and what prints one expression alone for
/// it, if it asks for that.
type Kind = (&'static str, Option<Alone>);

/// What the recorder's `fieldTypes` writes: the type of every field
/// of the file, each printed by `alone`, in the order of their places.
/// A place past the end of the text is 0, as in a file set of Go.
fn field_types(config: Config, source: Source<'_>, alone: Alone) -> Vec<u8> {
    let tree = source.tree;
    let place = |pos: Pos| Some(pos.offset()).filter(|&at| at <= source.src.len());
    let mut all = Vec::new();
    // Only what the file holds: the parser also keeps nodes that it
    // made and then gave up.
    let (mut level, mut held) = (vec![Node::File], Vec::new());
    while !level.is_empty() {
        for &node in &level {
            children(tree, node, &mut held);
            let Node::Field(field) = node else {
                continue;
            };
            let ty = tree.get(field).ty;
            let printed = alone(config, source, ty);
            let text = printed.map_or_else(|_| "error".to_owned(), |out| quote_bytes(&out));
            let (pos, end) = (place(tree.pos(ty)), place(tree.end(ty)));
            all.push((pos.unwrap_or(0), end.unwrap_or(0), text));
        }
        level.clear();
        mem::swap(&mut level, &mut held);
    }
    all.sort_by_key(|&(pos, end, _)| (pos, end));
    let lines = all
        .iter()
        .map(|(pos, end, text)| format!("{pos} {end} {text}\n"));
    lines.collect::<Vec<_>>().concat().into_bytes()
}

/// The answer for the input of a record: a header, and a text after a
/// line feed or the path of its file after ` @`.
fn answer(input: &[u8]) -> String {
    let end = input.iter().position(|&byte| byte == b'\n');
    let (header, text) = input.split_at(end.unwrap_or(input.len()));
    let header = str::from_utf8(header).unwrap_or_default();
    let path = header.split_once(" @");
    let header = path.map_or(header, |(header, _)| header);
    let src = path.map_or_else(
        || Cow::Borrowed(text.get(1..).unwrap_or_default()),
        |(_, path)| Cow::Owned(std::fs::read(Path::new(THIRD_PARTY).join(path)).unwrap()),
    );
    let kinds: [Kind; 3] = [
        ("print ", None),
        ("types ", Some(print_expr)),
        ("bare ", Some(print_bare)),
    ];
    let asked = kinds
        .into_iter()
        .find_map(|(kind, alone)| Some((header.strip_prefix(kind)?, alone)));
    let out = asked.map_or_else(
        || source(&src).ok(),
        |(numbers, alone)| print(numbers, &src, alone),
    );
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
    assert_eq!(compared, Ok(3650));
}

#[test]
fn fixtures_agree_with_go() {
    let count = recorded::compare_file("GOFMT_FIXTURES", answer).unwrap();
    assert!(count.is_none_or(|count| count >= 8_000), "{count:?}");
}
