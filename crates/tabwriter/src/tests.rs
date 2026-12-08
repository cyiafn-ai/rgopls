//! The writer against Go's `text/tabwriter`: the cases of Go's own test,
//! and what a Go program records for random texts and layouts.

use gosyntax::literal::quote_bytes;

use super::{Flags, Layout, Writer};

/// Go's answers for the cases of the table in its `tabwriter_test.go`.
const SEEDS: &[u8] = include_bytes!("seeds.tsv");

/// A recorded input: a line that names the layout, and the text.
struct Case<'input> {
    layout: Layout,
    text: &'input [u8],
}

fn case(input: &[u8]) -> Option<Case<'_>> {
    let end = input.iter().position(|&byte| byte == b'\n')?;
    let (header, text) = input.split_at(end);
    let mut numbers = str::from_utf8(header).ok()?.split(' ');
    let mut number = || numbers.next()?.parse::<usize>().ok();
    let layout = Layout {
        minwidth: number()?,
        tabwidth: number()?,
        padding: number()?,
        padchar: u8::try_from(number()?).ok()?,
        flags: Flags::from_bits(u8::try_from(number()?).ok()?),
    };
    let text = text.get(1..)?;
    Some(Case { layout, text })
}

/// What the writer makes of a recorded input when the text reaches it in
/// pieces of `step` bytes, quoted as the recorder quotes Go's output.
fn answer_in_pieces(input: &[u8], step: usize) -> String {
    let Some(case) = case(input) else {
        return "the input names no layout".to_owned();
    };
    let mut writer = Writer::new(Vec::new(), case.layout);
    for piece in case.text.chunks(step) {
        writer.write(piece);
    }
    writer.flush();
    quote_bytes(&writer.into_output())
}

fn answer(input: &[u8]) -> String {
    answer_in_pieces(input, usize::MAX)
}

#[test]
fn the_cases_of_gos_test_come_out_as_go_writes_them() {
    assert_eq!(recorded::compare(SEEDS, answer), Ok(453));
}

#[test]
fn the_size_of_the_pieces_does_not_change_the_output() {
    for step in [1, 2, 3, 5, 8] {
        let pieces = |input: &[u8]| answer_in_pieces(input, step);
        assert_eq!(recorded::compare(SEEDS, pieces), Ok(453), "step {step}");
    }
}

#[test]
fn fixtures_agree_with_go() {
    let count = recorded::compare_file("TABWRITER_FIXTURES", answer).unwrap();
    assert!(count.is_none_or(|count| count >= 100_000), "{count:?}");
}

#[test]
fn a_writer_can_be_used_again_after_a_flush() {
    let layout = Layout {
        minwidth: 0,
        tabwidth: 8,
        padding: 1,
        padchar: b' ',
        flags: Flags::NONE,
    };
    let mut writer = Writer::new(Vec::new(), layout);
    writer.write(b"a\tb\n");
    // The first flush comes inside an escape, which hides a tab. Go ends
    // the escape there: the text after the flush is in cells again.
    writer.write(b"ccc\t\xffd\te");
    writer.flush();
    writer.write(b"eeeee\tf\ng\th\n");
    writer.flush();
    let want = b"a   b\nccc \xffd\teeeeee f\ng     h\n";
    assert_eq!(writer.output().as_slice(), want);
}

#[test]
fn a_line_with_many_cells_does_not_exhaust_the_stack() {
    let layout = Layout {
        minwidth: 0,
        tabwidth: 8,
        padding: 0,
        padchar: b'.',
        flags: Flags::NONE,
    };
    let cells = 200_000;
    let mut text = b"x\t".repeat(cells);
    text.extend_from_slice(b"\n");
    text.extend_from_slice(&b"\t".repeat(cells));
    let mut writer = Writer::new(Vec::new(), layout);
    writer.write(&text);
    writer.flush();
    // Each cell but the last of a line is one byte wide, so Go writes the
    // first line as it is and a dot for each column of the second.
    let mut want = b"x".repeat(cells);
    want.push(b'\n');
    want.extend_from_slice(&b".".repeat(cells - 1));
    assert!(writer.into_output() == want, "the output differs");
}
