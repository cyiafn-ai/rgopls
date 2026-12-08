//! `TestParseDepthLimit`, and what the parser does with source that
//! nests deeper than its stack or its tree has room for.

use super::super::state::{Budget, Progress};
use super::super::{
    Goal, Mode, Parsed, SHALLOW, attempt, parse_expr, parse_file, parse_without_thread,
};
use crate::ast::{IfStmt, ParenExpr};
use crate::literal::unquote_bytes;

/// What Go says about source that nests too deep.
const TOO_DEEP: &str = "exceeded max nesting depth";

/// What `tools/gofixtures -depths` records: the rows of upstream's
/// `parseDepthTests` and some of this parser's own, each with its name,
/// its quoted source and the smallest number of repetitions at which
/// `go/parser` says that the source nests too deep. The part of a source
/// inside `«»` is repeated. A second pair inside the first is where the
/// repetition stops, so that `«(«1»)»` gives `(((1)))`.
const ROWS: &str = include_str!("depths.tsv");

/// Splits `pre«mid»post` into its three parts.
fn split(format: &str) -> Option<[&str; 3]> {
    let (pre, rest) = format.split_once('«')?;
    let (mid, post) = rest.rsplit_once('»')?;
    Some([pre, mid, post])
}

/// The source of `format` with its repeated part written `count` times.
fn expand(format: &str, count: usize) -> String {
    let [pre, mid, post] = split(format).unwrap();
    let mid = match split(mid) {
        Some([left, base, right]) => [&left.repeat(count), base, &right.repeat(count)].concat(),
        None => mid.repeat(count),
    };
    [pre, &mid, post].concat()
}

/// The messages of the errors of `parsed`.
fn messages(parsed: &Parsed) -> Vec<&str> {
    let errors = parsed.errors.iter();
    errors.map(|error| error.message.as_str()).collect()
}

/// Checks the rows from `from` up to `to`: one repetition less than Go
/// needs to call the nesting too deep parses, and with that one the
/// parser reports Go's error and nothing else.
fn assert_depth_limit(from: usize, to: usize) {
    let mut rows = 0;
    for row in ROWS.lines().take(to).skip(from) {
        let [name, quoted, least] = row.split('\t').collect::<Vec<_>>()[..] else {
            panic!("no three columns in {row}");
        };
        let format = String::from_utf8(unquote_bytes(quoted.as_bytes()).unwrap().into_owned());
        let (format, least): (String, usize) = (format.unwrap(), least.parse().unwrap());
        let small = parse_file(expand(&format, least - 1).as_bytes(), Mode::PARSE_COMMENTS);
        assert_eq!(messages(&small), [""; 0], "{name}: under the limit");
        assert!(small.tree.file().name.is_some(), "{name}: under the limit");
        let big = parse_file(expand(&format, least).as_bytes(), Mode::PARSE_COMMENTS);
        assert_eq!(messages(&big), [TOO_DEEP], "{name}: at the limit");
        assert_eq!(big.tree.file().name, None, "{name}: at the limit");
        rows += 1;
    }
    assert_eq!(rows, to - from, "rows {from} to {to}");
}

#[test]
fn nesting_is_limited_as_in_go_for_types() {
    assert_depth_limit(0, 9);
}

#[test]
fn nesting_is_limited_as_in_go_for_literals_and_operands() {
    assert_depth_limit(9, 21);
}

#[test]
fn nesting_is_limited_as_in_go_for_operators_and_calls() {
    assert_depth_limit(21, 29);
}

#[test]
fn nesting_is_limited_as_in_go_for_statements() {
    assert_depth_limit(29, 44);
}

#[test]
fn nesting_is_limited_as_in_go_for_the_deepest_call_chains() {
    assert_depth_limit(44, 49);
}

#[test]
fn source_too_deep_for_the_stack_is_parsed_again_on_a_larger_one() {
    let src = expand("«(«x»)»", 1000);
    let (_, progress) = attempt(src.as_bytes(), Mode::NONE, Goal::Expr, SHALLOW);
    assert_eq!(progress, Progress::OutOfStack);
    let parsed = parse_expr(src.as_bytes(), Mode::NONE);
    assert_eq!(parsed.errors, []);
    assert_eq!(parsed.tree.all::<ParenExpr>().len(), 1000);
}

#[test]
fn without_a_larger_stack_deep_source_is_too_deep() {
    let deep = expand("«(«x»)»", 1000);
    let parsed = parse_without_thread(deep.as_bytes(), Mode::NONE, Goal::Expr);
    assert_eq!(messages(&parsed), [TOO_DEEP]);
    assert_eq!(parsed.expr, None);
    let shallow = expand("«(«x»)»", 50);
    let parsed = parse_without_thread(shallow.as_bytes(), Mode::NONE, Goal::Expr);
    assert_eq!(parsed.errors, []);
    assert!(parsed.expr.is_some());
}

#[test]
fn a_tree_without_room_for_its_nodes_is_dropped() {
    let src = b"package p; var a, b, c, d = e, f, g, h";
    let room = |nodes| Budget { nodes, ..SHALLOW };
    let (parsed, _) = attempt(src, Mode::NONE, Goal::File, room(8));
    assert_eq!(
        messages(&parsed),
        ["file too large: the syntax tree has no room for its nodes"]
    );
    assert_eq!(parsed.tree.file().name, None);
    let (parsed, _) = attempt(src, Mode::NONE, Goal::File, room(9));
    assert_eq!(parsed.errors, []);
    assert!(parsed.tree.file().name.is_some());
}

#[test]
fn a_long_file_is_not_a_deep_one() {
    // Every production that counts its nesting, one after another more
    // often than Go's limit: a count that is not given back would add up.
    let line = "if x{var _[]T=-T{}}\n";
    let src = ["package p; func f() {\n", &line.repeat(100_001), "}\n"].concat();
    let parsed = parse_file(src.as_bytes(), Mode::NONE);
    assert_eq!(parsed.errors, []);
    assert_eq!(parsed.tree.all::<IfStmt>().len(), 100_001);
}
