//! The crate against what `tools/gofixtures` records of Go's `go/printer`
//! and `go/format`.

mod ported;

use std::borrow::Cow;
use std::mem;
use std::path::Path;
use std::time::Duration;

use gosyntax::ast::{ExprId, Node, Pos, Spec, children};
use gosyntax::literal::quote_bytes;
use gosyntax::parser::{Mode as ParseMode, parse_file};

use crate::{
    Config, Mode, Source, TooDeep, print_bare, print_decl, print_expr, print_file, print_type_spec,
    source,
};

/// Go's answers for the files and texts of its own tests, for the texts
/// that the recorder lists, and for 300 random texts.
const SEEDS: &[u8] = include_bytes!("seeds.tsv");

/// The copy of Go's tests, which the paths of the seeds are in.
const THIRD_PARTY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/go/src");

/// What a `print` header asks for: the file of `src` printed with the
/// mode, the tab width and the indentation that `numbers` gives. A
/// `types` or a `bare` header asks for the types of its fields
/// instead, each printed alone, and a `decls` header for its
/// declarations.
fn print(numbers: &str, src: &[u8], asked: Asked) -> Option<Vec<u8>> {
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
    match asked {
        Asked::File => print_file(config, source).ok(),
        Asked::Fields(alone) => Some(field_types(config, source, alone)),
        Asked::Decls => Some(decls_alone(config, source)),
        Asked::TypeSpecs => Some(type_specs_alone(config, source)),
    }
}

/// What a header asks to be printed.
#[derive(Clone, Copy)]
enum Asked {
    /// The file.
    File,
    /// The type of every field, each by the function given.
    Fields(Alone),
    /// Every declaration without its doc comment.
    Decls,
    /// Every type spec without its comments.
    TypeSpecs,
}

/// Where `pos` is in a file set of Go: 0 past the end of the text.
fn place(source: Source<'_>, pos: Pos) -> usize {
    Some(pos.offset())
        .filter(|&at| at <= source.src.len())
        .unwrap_or(0)
}

/// What the recorder's `declsAlone` writes: every declaration of the
/// file printed by [`print_decl`], with where it starts and ends.
fn decls_alone(config: Config, source: Source<'_>) -> Vec<u8> {
    let tree = source.tree;
    let lines = tree.list(tree.file().decls).iter().map(|&d| {
        let printed = print_decl(config, source, d);
        let text = printed.map_or_else(|_| "error".to_owned(), |out| quote_bytes(&out));
        let (pos, end) = (place(source, tree.pos(d)), place(source, tree.end(d)));
        format!("{pos} {end} {text}\n")
    });
    lines.collect::<Vec<_>>().concat().into_bytes()
}

/// What prints one expression alone: [`print_expr`] for a `types`
/// header, [`print_bare`] for a `bare` one.
type Alone = fn(Config, Source<'_>, ExprId) -> Result<Vec<u8>, TooDeep>;

/// What the recorder's `typeSpecsAlone` writes: every type spec of the
/// file printed by [`print_type_spec`], with where it starts and ends,
/// in the order of Go's `ast.Inspect`.
fn type_specs_alone(config: Config, source: Source<'_>) -> Vec<u8> {
    let tree = source.tree;
    let mut lines = Vec::new();
    // Go's `ast.Inspect`: a node, then what it holds, in order.
    let mut ahead = vec![Node::File];
    while let Some(node) = ahead.pop() {
        let first = ahead.len();
        children(tree, node, &mut ahead);
        ahead.get_mut(first..).unwrap_or_default().reverse();
        let Node::Spec(spec) = node else {
            continue;
        };
        let Spec::Type(s) = spec.kind() else {
            continue;
        };
        let printed = print_type_spec(config, source, s);
        let text = printed.map_or_else(|_| "error".to_owned(), |out| quote_bytes(&out));
        let (pos, end) = (place(source, tree.pos(node)), place(source, tree.end(node)));
        lines.push(format!("{pos} {end} {text}\n"));
    }
    lines.concat().into_bytes()
}

/// The start of a header, and what it asks to be printed.
type Kind = (&'static str, Asked);

/// What the recorder's `fieldTypes` writes: the type of every field
/// of the file, each printed by `alone`, in the order of their places.
/// A place past the end of the text is 0, as in a file set of Go.
fn field_types(config: Config, source: Source<'_>, alone: Alone) -> Vec<u8> {
    let tree = source.tree;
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
            all.push((
                place(source, tree.pos(ty)),
                place(source, tree.end(ty)),
                text,
            ));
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
    let kinds: [Kind; 5] = [
        ("print ", Asked::File),
        ("types ", Asked::Fields(print_expr)),
        ("bare ", Asked::Fields(print_bare)),
        ("decls ", Asked::Decls),
        ("specs ", Asked::TypeSpecs),
    ];
    let asked = kinds
        .into_iter()
        .find_map(|(kind, asked)| Some((header.strip_prefix(kind)?, asked)));
    let out = asked.map_or_else(
        || source(&src).ok(),
        |(numbers, asked)| print(numbers, &src, asked),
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
    assert_eq!(compared, Ok(4750));
}

#[test]
fn fixtures_agree_with_go() {
    let count = recorded::compare_file("GOFMT_FIXTURES", answer).unwrap();
    assert!(count.is_none_or(|count| count >= 8_000), "{count:?}");
}
