//! The comparison with `math/big` itself, on the answers that
//! `tools/gofixtures` records, and the tests of what a record cannot
//! show.

use std::cmp::Ordering;
use std::time::Duration;

mod float;
mod int;
mod rat;

/// Go's answers for the operations of the gate.
const RECORDED: &[u8] = include_bytes!("recorded.tsv");

/// The result of a comparison as Go's `Cmp` gives it.
fn order(ordering: Ordering) -> i64 {
    match ordering {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// `1` or `0`, as the recorder writes a truth.
fn flag(truth: bool) -> &'static str {
    if truth { "1" } else { "0" }
}

/// What this crate answers for the operation of a record. Where Go
/// panics, the crate has no answer, which is written `panic`.
fn answer(input: &[u8]) -> String {
    let input = String::from_utf8_lossy(input);
    let (operation, operands) = input.split_once(' ').unwrap_or((&input, ""));
    let answer = match operation.split_once('.') {
        Some(("int", name)) => int::answer(name, operands),
        Some(("rat", name)) => rat::answer(name, operands),
        Some(("float", name)) => float::answer(name, operands),
        _ => Some(format!("no operation {operation}")),
    };
    recorded::shorten(answer.unwrap_or_else(|| "panic".to_owned()))
}

/// How long the comparison of the gate may take. It takes a second,
/// and a wrong loop in arithmetic may never end.
const LIMIT: Duration = Duration::from_secs(30);

#[test]
fn the_recorded_answers_of_the_gate_agree() {
    let compared = recorded::within(LIMIT, || recorded::compare(RECORDED, answer));
    let count = compared
        .expect("the comparison ends within the limit")
        .unwrap();
    assert!(count > 2000, "only {count} records");
}

#[test]
fn a_recorded_file_agrees() {
    recorded::compare_file("GOBIG_FIXTURES", answer).unwrap();
}
