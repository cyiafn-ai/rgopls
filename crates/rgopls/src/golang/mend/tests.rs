//! gopls's parse of files with syntax errors against its own.

use std::fmt::Write as _;

use gosyntax::ast::{Expr, Node, children, go_name};
use gosyntax::literal::quote_bytes;

use super::{Fix, parse};
use crate::golang::mend::Text;

/// What gopls's parse makes of files that its fixes change, and of 300
/// short files of its own source after random edits that likely break
/// them.
const MENDED: &[u8] = include_bytes!("mended.tsv");

/// gopls's number of `fix`.
const fn number(fix: Fix) -> u8 {
    match fix {
        Fix::Curlies => 1,
        Fix::DanglingSelector => 2,
        Fix::DeferOrGo => 3,
        Fix::ArrayType => 4,
        Fix::Init => 5,
        Fix::PhantomSelector => 6,
        Fix::EmptySwitch => 7,
    }
}

/// The answer as the recorder writes it: the fixes, the text gopls ended
/// with, and every node of the tree with its places.
fn mended(src: &[u8]) -> String {
    let mended = parse(src);
    let fixes: Vec<String> = mended
        .fixes
        .iter()
        .map(|&fix| number(fix).to_string())
        .collect();
    let text = mended
        .src
        .as_deref()
        .map_or_else(|| "-".to_owned(), quote_bytes);
    let mut out = format!("fixes {}\n{text}", fixes.join(" "));
    let tree = &mended.parsed.tree;
    let src = mended.src.as_deref().unwrap_or(src);
    let (mut next, mut inner) = (vec![Node::File], Vec::new());
    while let Some(node) = next.pop() {
        let (pos, end) = (Text::number(tree.pos(node)), Text::number(tree.end(node)));
        write!(out, "\n{} {pos}-{end}", go_name(tree, node)).unwrap();
        if let Node::Expr(id) = node
            && let Expr::Ident(ident) = id.kind()
        {
            let name = tree.get(ident).name(src);
            write!(out, " {}", String::from_utf8_lossy(name)).unwrap();
        }
        // Go's parser gives a file without a package clause an empty
        // name, which the tree here does not hold.
        if node == Node::File && tree.file().name.is_none() {
            out.push_str("\nIdent 0-0 ");
        }
        children(tree, node, &mut inner);
        while let Some(child) = inner.pop() {
            next.push(child);
        }
    }
    out
}

#[test]
fn the_seeds_are_mended_as_in_gopls() {
    assert_eq!(recorded::compare(MENDED, mended), Ok(333));
}

#[test]
fn mending_agrees() {
    let count = recorded::compare_file("RGOPLS_MENDED", mended).unwrap();
    assert!(count.is_none_or(|count| count >= 20_000), "{count:?}");
}
