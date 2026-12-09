//! Go's `TestExprString`, from `exprstring_test.go` of `go/types` in
//! the third-party tree, what is observed for `expr`, and the text of
//! an expression where the records do not reach.

use gosyntax::ast::{Expr, ExprId, Node, Tree, children};
use gosyntax::literal::unquote;
use gosyntax::parser::{Mode, Parsed, parse_expr, parse_file};

use gounicode::lossy;

use crate::exprstring::write_within;
use crate::{expr_string, write_expr};

/// Go's test file, which has the table of sources and their texts.
const UPSTREAM: &[u8] =
    include_bytes!("../../../../third_party/go/src/go/types/exprstring_test.go");

/// Every expression under `node` and `node` itself if it is one: what
/// Go's `ast.Inspect` comes by.
fn exprs_under(tree: &Tree, node: Node) -> Vec<ExprId> {
    let mut found = Vec::new();
    let mut todo = vec![node];
    while let Some(node) = todo.pop() {
        if let Node::Expr(x) = node {
            found.push(x);
        }
        children(tree, node, &mut todo);
    }
    found
}

/// What is observed of the source that the word `program` stands for:
/// the text of the expression that the parser gives, then the texts of
/// every expression in it in the order of their bytes, a line each.
///
/// The writer calls itself for what is inside an expression, and
/// keeps a list from a depth that no source of a record has. So each
/// text is written again with the list from the depths 0 to 3, and
/// the answer says where one of those differs.
pub(super) fn of_expr(program: &str) -> Option<String> {
    let src = recorded::unescape(program)?;
    let parsed = parse_expr(&src, Mode::NONE);
    let text = |x| {
        let text = expr_string(&parsed.tree, &src, x);
        let shallow = (0..4).find(|&deep| {
            let mut bytes = Vec::new();
            write_within(deep, &mut bytes, (&parsed.tree, &src), x);
            lossy(&bytes) != text
        });
        shallow.map_or(text, |deep| format!("the list from depth {deep} differs"))
    };
    let under = parsed.expr.map(|x| exprs_under(&parsed.tree, x.into()));
    let mut lines: Vec<String> = under.iter().flatten().map(|&x| text(Some(x))).collect();
    lines.sort_unstable();
    lines.insert(0, text(parsed.expr));
    Some(lines.join("\n"))
}

/// The value of the string literal `x` of Go's test file.
fn string_of(file: &Parsed, x: ExprId) -> String {
    let Expr::BasicLit(literal) = x.kind() else {
        panic!("{x:?} is no literal");
    };
    let value = file.tree.get(literal).value(UPSTREAM);
    unquote(str::from_utf8(&value).unwrap())
        .unwrap()
        .into_owned()
}

/// The entries of Go's `testExprs`: a source and the text that Go
/// expects for it.
fn upstream_entries() -> Vec<(String, String)> {
    let file = parse_file(UPSTREAM, Mode::NONE);
    assert_eq!(file.errors, []);
    let tree = &file.tree;
    let is_table = |x: &ExprId| {
        let Expr::CompositeLit(literal) = x.kind() else {
            return None;
        };
        let literal = tree.get(literal);
        let Expr::ArrayType(array) = literal.ty?.kind() else {
            return None;
        };
        (expr_string(tree, UPSTREAM, Some(tree.get(array).elt)) == "testEntry").then_some(literal)
    };
    let table = exprs_under(tree, Node::File)
        .iter()
        .find_map(is_table)
        .unwrap();
    // `dup("x")` expects the source back, and `{"x", "y"}` has both.
    let entry = |&x: &ExprId| {
        let parts = if let Expr::Call(call) = x.kind() {
            tree.get(call).args
        } else if let Expr::CompositeLit(pair) = x.kind() {
            tree.get(pair).elts
        } else {
            panic!("{x:?} is no entry");
        };
        let (Some(&src), Some(&text)) = (tree.list(parts).first(), tree.list(parts).last()) else {
            panic!("{x:?} is empty");
        };
        (string_of(&file, src), string_of(&file, text))
    };
    tree.list(table.elts).iter().map(entry).collect()
}

/// Go's `TestExprString`.
#[test]
fn go_expr_string_test() {
    let entries = upstream_entries();
    assert_eq!(entries.len(), 78);
    for (src, want) in entries {
        let parsed = parse_expr(src.as_bytes(), Mode::NONE);
        assert_eq!(parsed.errors, [], "{src}");
        let got = expr_string(&parsed.tree, src.as_bytes(), parsed.expr);
        assert_eq!(got, want, "{src}");
    }
}

#[test]
fn no_expression_is_written_as_go_writes_nil() {
    assert_eq!(expr_string(&Tree::default(), b"", None), "(ast: <nil>)");
    // The parser gives up on a source that is nested too deep, and
    // gives no expression.
    let src = format!("{}x", "(".repeat(100_001));
    let parsed = parse_expr(src.as_bytes(), Mode::NONE);
    assert_eq!(parsed.expr, None);
    let text = expr_string(&parsed.tree, src.as_bytes(), parsed.expr);
    assert_eq!(text, "(ast: <nil>)");
}

#[test]
fn the_text_is_written_after_what_is_there() {
    let src = b"a . b [ c ]";
    let parsed = parse_expr(src, Mode::NONE);
    let mut out = b"x: ".to_vec();
    write_expr(&mut out, &parsed.tree, src, parsed.expr);
    assert_eq!(out, b"x: a.b[c]");
}

#[test]
fn bytes_that_are_no_utf8_are_written_as_the_replacement_character() {
    // The last literal is an encoding that is cut off after two of
    // its three bytes: each byte is one character, as in Go.
    let src = b"f(\"\xff\xfe\", `\xc3`, \"\xe2\x82\")";
    let parsed = parse_expr(src, Mode::NONE);
    let text = expr_string(&parsed.tree, src, parsed.expr);
    assert_eq!(
        text,
        "f(\"\u{fffd}\u{fffd}\", `\u{fffd}`, \"\u{fffd}\u{fffd}\")"
    );
}

/// Go's parser takes an expression 100,000 deep, and Go writes it by
/// calling itself. Here nothing may depend on the depth of the stack.
#[test]
fn an_expression_100000_deep_is_written() {
    const DEPTH: usize = 99_990;
    let src = format!("{}x{}", "(".repeat(DEPTH), ")".repeat(DEPTH));
    let parsed = parse_expr(src.as_bytes(), Mode::NONE);
    assert_eq!(parsed.errors, []);
    assert_eq!(expr_string(&parsed.tree, src.as_bytes(), parsed.expr), src);
    let sources = [
        format!("{}x", "*[]".repeat(DEPTH / 2)),
        // Pieces of every kind wait behind the first operand.
        format!(
            "x{}",
            " + f(struct{a, b func(x []int) T}{}, y...)".repeat(2000)
        ),
        format!(
            "x{}",
            ".(interface{m(a int) (b, c T); E})[i:j:k]".repeat(2000)
        ),
    ];
    for src in sources {
        let parsed = parse_expr(src.as_bytes(), Mode::NONE);
        assert_eq!(parsed.errors, []);
        assert_eq!(expr_string(&parsed.tree, src.as_bytes(), parsed.expr), src);
    }
}
