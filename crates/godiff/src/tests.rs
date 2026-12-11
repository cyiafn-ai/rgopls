//! Compares the edits with the ones Go's `internal/diff` gave.

use crate::diff;

/// Go's edits of the seeds: `tools/gofixtures` writes them.
const SEEDS: &[u8] = include_bytes!("diffs.tsv");

/// The edits of the texts in `input`, two hex texts with a space
/// between, written as the recorder writes Go's.
fn edits(input: &[u8]) -> String {
    let input = str::from_utf8(input).unwrap();
    let (before, after) = input.split_once(' ').unwrap();
    let (before, after) = (
        hexcode::decode(before).unwrap(),
        hexcode::decode(after).unwrap(),
    );
    let edits = diff(&before, &after);
    let shown: Vec<String> = edits
        .iter()
        .map(|edit| {
            format!(
                "{},{},{}",
                edit.start,
                edit.end,
                hexcode::encode(edit.new.as_bytes())
            )
        })
        .collect();
    shown.join(" ")
}

#[test]
fn the_edits_are_go_s_for_the_seeds() {
    assert_eq!(recorded::compare(SEEDS, edits), Ok(313));
}

#[test]
fn the_edits_are_go_s_for_a_recording() {
    // GODIFF_FIXTURES names a file that `tools/gofixtures` wrote.
    let compared = recorded::compare_file("GODIFF_FIXTURES", edits).unwrap();
    if let Some(count) = compared {
        assert!(count > 0);
    }
}
