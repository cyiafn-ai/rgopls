//! gopls's document symbols against those found here.

use std::fmt::Write as _;

use gosyntax::literal::quote;
use protocol::Range;

use super::{Kind, Symbols, symbols};
use crate::golang::File;

/// The symbols gopls finds in 14 files written for them, in the files
/// of `../folding.tsv` and in 300 short files of its source after random
/// edits, half of them likely broken.
const SYMBOLS: &[u8] = include_bytes!("symbols.tsv");

/// gopls's name of `kind`, which the recorder prints.
const fn named(kind: Kind) -> &'static str {
    match kind {
        Kind::Class => "Class",
        Kind::Method => "Method",
        Kind::Field => "Field",
        Kind::Interface => "Interface",
        Kind::Function => "Function",
        Kind::Variable => "Variable",
        Kind::Constant => "Constant",
        Kind::Struct => "Struct",
    }
}

/// `range` as the recorder writes it, with no range as `0:0-0:0`.
fn spanned(range: Option<Range>) -> String {
    let Range { start, end } = range.unwrap_or_default();
    format!(
        "{}:{}-{}:{}",
        start.line, start.character, end.line, end.character
    )
}

/// The answer as the recorder writes it: a line for each symbol,
/// children after their parent with a dot more in front.
fn symbolled(src: &[u8]) -> String {
    let file = File::parse(src);
    let Symbols { all, top } = symbols(&file);
    let mut lines = Vec::new();
    let mut next: Vec<(usize, usize)> = top.iter().rev().map(|&at| (at, 0)).collect();
    while let Some((at, depth)) = next.pop() {
        let symbol = &all[at];
        let mut line = ".".repeat(depth);
        write!(
            line,
            "{} {} {} {} {}",
            named(symbol.kind),
            quote(&symbol.name),
            quote(&symbol.detail),
            spanned(symbol.range),
            spanned(symbol.selection)
        )
        .unwrap();
        lines.push(line);
        next.extend(
            symbol
                .children
                .iter()
                .rev()
                .map(|&child| (child, depth + 1)),
        );
    }
    lines.join("\n")
}

#[test]
fn the_seeds_have_the_symbols_gopls_finds() {
    assert_eq!(recorded::compare(SYMBOLS, symbolled), Ok(400));
}

/// With `RGOPLS_SYMBOLS` naming the file that `record.sh symbols`
/// writes, every file there has the symbols gopls finds.
#[test]
fn symbols_agree() {
    let count = recorded::compare_file("RGOPLS_SYMBOLS", symbolled).unwrap();
    assert!(count.is_none_or(|count| count >= 30_000), "{count:?}");
}
