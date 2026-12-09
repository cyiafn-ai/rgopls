//! Tests of the slots of a tree's expressions.

use std::collections::HashSet;

use crate::ast::{Node, Slots, children};
use crate::parser::{Mode, parse_file};

#[test]
fn every_expression_of_a_tree_has_a_slot_of_its_own() {
    let src = b"package p\n\nconst a, b = (1 + f(x)) * -y, []int{1: 2}\n\nfunc f(m map[T]chan int) { _ = m[a].b.(T) }\n";
    let parsed = parse_file(src, Mode::NONE);
    let slots = Slots::of(&parsed.tree);
    let (mut todo, mut seen) = (vec![Node::File], HashSet::new());
    while let Some(node) = todo.pop() {
        if let Node::Expr(x) = node {
            assert!(slots.at(x) < slots.len(), "{x:?}");
            assert!(seen.insert(slots.at(x)), "{x:?} shares a slot");
        }
        children(&parsed.tree, node, &mut todo);
    }
    assert_eq!(seen.len(), slots.len());
    assert!(!slots.is_empty());
}

#[test]
fn a_tree_without_expressions_has_no_slot() {
    let parsed = parse_file(b"", Mode::NONE);
    let slots = Slots::of(&parsed.tree);
    assert_eq!((slots.len(), slots.is_empty()), (0, true));
}
