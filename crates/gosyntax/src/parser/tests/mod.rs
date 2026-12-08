//! The tests of `go/parser`, and the comparison with `go/parser` itself.

mod depth;
mod dump;
mod errors;
mod fixtures;
mod ported;

use std::fs;

use super::{Mode, parse_file};
use crate::ast::{Expr, Node, Spec, Tree, ValueSpec, children};
use crate::literal::unquote_bytes;

/// The directory of upstream's tests of `go/parser`.
const UPSTREAM: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../third_party/go/src/go/parser"
);

/// The strings of the table `table` in upstream's test file `file`: a
/// package variable that is a list of string literals.
fn strings_of(file: &str, table: &str) -> Vec<Vec<u8>> {
    let src = fs::read(format!("{UPSTREAM}/{file}")).unwrap();
    let parsed = parse_file(&src, Mode::NONE);
    assert_eq!(parsed.errors, [], "errors in {file}");
    let tree = &parsed.tree;
    let named = |spec: &&ValueSpec| {
        let names = tree.list(spec.names);
        names
            .iter()
            .any(|&name| tree.get(name).name(&src) == table.as_bytes())
    };
    let spec = tree.all::<ValueSpec>().iter().find(named).unwrap();
    let &[value] = tree.list(spec.values) else {
        panic!("{table} has no single value");
    };
    let Expr::CompositeLit(list) = value.kind() else {
        panic!("{table} is no list");
    };
    let strings = tree.list(tree.get(list).elts).iter().map(|elt| {
        let Expr::BasicLit(string) = elt.kind() else {
            panic!("{table} holds more than literals");
        };
        unquote_bytes(&tree.get(string).value(&src))
            .unwrap()
            .into_owned()
    });
    strings.collect()
}

/// Every node of the file of `tree`, parents before children and
/// children in source order: the order of Go's `ast.Inspect`.
fn preorder(tree: &Tree) -> Vec<Node> {
    let mut nodes = Vec::new();
    let mut pending = vec![Node::File];
    while let Some(node) = pending.pop() {
        nodes.push(node);
        let from = pending.len();
        children(tree, node, &mut pending);
        if let Some(added) = pending.get_mut(from..) {
            added.reverse();
        }
    }
    nodes
}

#[test]
fn spec_kinds_are_told_apart() {
    let parsed = parse_file(
        b"package p; import \"a\"; var x int; type T int",
        Mode::NONE,
    );
    let kinds: Vec<&str> = (parsed.tree.all::<crate::ast::GenDecl>().iter())
        .flat_map(|decl| parsed.tree.list(decl.specs))
        .map(|spec| match spec.kind() {
            Spec::Import(_) => "import",
            Spec::Value(_) => "value",
            Spec::Type(_) => "type",
        })
        .collect();
    assert_eq!(kinds, ["import", "value", "type"]);
}
