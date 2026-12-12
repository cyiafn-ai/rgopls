//! Deep nesting: expressions and chains of constants past what one
//! stack holds.

use std::fmt::Write as _;

use gosyntax::ast::{Node, Tree, children};
use gosyntax::parser::{Mode, parse_file};
use gotypes::Store;

use crate::deep::DEEPEST;
use crate::{Checked, Config, Source, Unchecked, check};

/// Checks the package of the one file `src` and answers what `read`
/// makes of the result, or why the package is not checked.
pub fn checked<R>(src: &str, read: impl FnOnce(&Store, &Checked) -> R) -> Result<R, Unchecked> {
    checked_tree(src, |store, checked, _| read(store, checked))
}

/// [`checked`] for a reader that also wants the tree of the file.
pub fn checked_tree<R>(
    src: &str,
    read: impl FnOnce(&Store, &Checked, &Tree) -> R,
) -> Result<R, Unchecked> {
    let parsed = parse_file(src.as_bytes(), Mode::ALL_ERRORS);
    let source = Source {
        name: "a.go",
        src: src.as_bytes(),
        parsed: &parsed,
    };
    let mut store = Store::new();
    let checked = check(&mut store, &Config::default(), "p", &[source])?;
    Ok(read(&store, &checked, &parsed.tree))
}

/// The nodes of `tree`, in the order of the source.
pub fn nodes(tree: &Tree) -> Vec<Node> {
    let (mut todo, mut found, mut inner) = (vec![Node::File], Vec::new(), Vec::new());
    while let Some(node) = todo.pop() {
        found.push(node);
        inner.clear();
        children(tree, node, &mut inner);
        todo.extend(inner.iter().rev());
    }
    found
}

/// How many errors the package of the one file `src` has and the
/// value of its constant `a`, or why it is not checked.
pub fn outcome(src: &str) -> Result<(usize, String), Unchecked> {
    checked(src, |store, checked| {
        let scope = store.packages.get(checked.pkg).unwrap().scope;
        let a = store
            .names
            .find("a")
            .and_then(|name| store.scopes.lookup(scope, name));
        let value = a.and_then(|a| store.objects.value(a));
        let value = value.map_or_else(|| "none".to_owned(), ToString::to_string);
        (checked.errors.len(), value)
    })
}

/// A file that declares the constant `a` as `value`.
fn constant(value: &str) -> String {
    format!("package p\n\nconst a = {value}\n")
}

#[test]
fn parentheses_nest_past_one_stack() {
    let deep = 50_000;
    let src = constant(&format!("{}7{}", "(".repeat(deep), ")".repeat(deep)));
    assert_eq!(outcome(&src), Ok((0, "7".to_owned())));
    let typed = constant(&format!("int8({}7{})", "(".repeat(deep), ")".repeat(deep)));
    assert_eq!(outcome(&typed), Ok((0, "7".to_owned())));
}

#[test]
fn operators_chain_past_one_stack() {
    let sum = constant(&"1 + ".repeat(30_000)).replace("+ \n", "+ 1\n");
    assert_eq!(outcome(&sum), Ok((0, "30001".to_owned())));
    let signs = constant(&format!("{}1", "- ".repeat(30_001)));
    assert_eq!(outcome(&signs), Ok((0, "-1".to_owned())));
    let right = constant(&format!(
        "{}1{}",
        "1 + (".repeat(20_000),
        ")".repeat(20_000)
    ));
    assert_eq!(outcome(&right), Ok((0, "20001".to_owned())));
}

#[test]
fn constants_chain_past_one_stack() {
    let mut src = "package p\n\nconst a = a1 + 1\n".to_owned();
    for at in 1..20_000 {
        writeln!(src, "const a{at} = a{} + 1", at + 1).unwrap();
    }
    src.push_str("const a20000 = 0\n");
    assert_eq!(outcome(&src), Ok((0, "20000".to_owned())));
}

#[test]
fn pointer_types_nest_past_one_stack() {
    let src = format!("package p\n\nconst a {}int = 1\n", "*".repeat(20_000));
    let (errors, value) = outcome(&src).unwrap();
    assert_eq!((errors, value.as_str()), (1, "unknown"));
}

/// A file whose constant `a` refers to the next of `links` constants,
/// and so on to the last, which is 0.
fn chain(links: usize) -> String {
    let mut src = "package p\n\nconst a = a1\n".to_owned();
    for at in 1..links {
        writeln!(src, "const a{at} = a{}", at + 1).unwrap();
    }
    writeln!(src, "const a{links} = 0").unwrap();
    src
}

#[test]
fn the_deepest_chain_is_checked_and_the_next_is_not() {
    let deepest = usize::try_from(DEEPEST).unwrap();
    assert_eq!(outcome(&chain(deepest - 2)), Ok((0, "0".to_owned())));
    assert_eq!(outcome(&chain(deepest - 1)), Err(Unchecked::Deep));
}
