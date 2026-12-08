//! The comparison with `go/parser` itself, on the answers that
//! `tools/gofixtures` records.

use std::fmt::Write as _;

use super::super::{Mode, parse_expr, parse_file};
use super::dump::dump;
use crate::literal::unquote_bytes;

/// Go's answers for the seeds of `tools/gofixtures`, so that the gate
/// compares without Go.
const SEEDS: &[u8] = include_bytes!("seeds.tsv");

/// The flags of [`Mode`] by their values in Go.
const FLAGS: [(u8, Mode); 5] = [
    (1, Mode::PACKAGE_CLAUSE_ONLY),
    (2, Mode::IMPORTS_ONLY),
    (4, Mode::PARSE_COMMENTS),
    (16, Mode::DECLARATION_ERRORS),
    (32, Mode::ALL_ERRORS),
];

/// The FNV-1a hash of `text`, as Go's `hash/fnv` computes it.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The text of what the parser makes of `src` in the mode that
/// `tools/gofixtures` calls `name`: `f` for a file or `e` for an
/// expression, and then the mode bits.
pub fn answer(src: &[u8], name: &str) -> String {
    let (kind, bits) = name.split_at(1);
    let bits: u8 = bits.parse().unwrap();
    let set = FLAGS.iter().filter(|(bit, _)| bits & bit != 0);
    let mode = set.fold(Mode::NONE, |mode, &(_, flag)| mode | flag);
    if kind == "e" {
        dump(src, &parse_expr(src, mode), true)
    } else {
        dump(src, &parse_file(src, mode), false)
    }
}

/// Compares the parser with every record of `recorded`. The answer is
/// the number of records, and what differs in the first few that do.
fn compare(recorded: &[u8]) -> (usize, String) {
    let mut count = 0;
    let mut different = 0;
    let mut report = String::new();
    for record in recorded.split(|&byte| byte == b'\n') {
        let mut columns = record.split(|&byte| byte == b'\t');
        let Some(quoted) = columns.next().filter(|quoted| !quoted.is_empty()) else {
            continue;
        };
        count += 1;
        let text = unquote_bytes(quoted).unwrap();
        for column in columns {
            let (name, want) = str::from_utf8(column).unwrap().split_once(':').unwrap();
            let got = answer(&text, name);
            if format!("{:x}", hash(&got)) == want {
                continue;
            }
            different += 1;
            if different <= 3 {
                let quoted = String::from_utf8_lossy(quoted);
                writeln!(report, "text {quoted} in mode {name} gives\n{got}").unwrap();
            }
        }
    }
    if different > 0 {
        writeln!(report, "{different} answers differ from Go's").unwrap();
    }
    (count, report)
}

#[test]
fn the_seeds_parse_as_go_parses_them() {
    let (count, report) = compare(SEEDS);
    assert!(report.is_empty(), "{report}");
    assert!(count > 300, "only {count} seeds");
}

/// With `GOSYNTAX_PARSER_FIXTURES` naming the file that
/// `tools/gofixtures` writes, every text there gets Go's answer in every
/// mode: the same tree, the same positions and the same errors.
#[test]
fn fixtures_agree_with_go() {
    let Some(path) = std::env::var_os("GOSYNTAX_PARSER_FIXTURES") else {
        return;
    };
    let (count, report) = compare(&std::fs::read(path).unwrap());
    assert!(report.is_empty(), "{report}");
    assert!(count > 100_000, "only {count} records");
}
