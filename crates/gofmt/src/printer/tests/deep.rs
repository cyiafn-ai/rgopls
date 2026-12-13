//! Trees that nest deep: no source that parses runs the printer out of
//! stack.

use std::thread;

use gosyntax::parser::{Mode as ParseMode, parse_file};

use super::super::deep::Stack;
use super::super::{Root, Source, attempt, print_file};
use crate::Config;
use crate::tests::limited;

/// What an attempt to print gives, if anything.
type Printed = Option<Vec<u8>>;

/// What the first attempt, with `budget` bytes of stack, and the whole
/// of `print_file` make of `src`.
fn both(src: &[u8], budget: usize) -> (Printed, Printed) {
    let parsed = parse_file(src, ParseMode::PARSE_COMMENTS);
    assert_eq!(parsed.errors.len(), 0, "parse errors");
    let source = Source {
        src,
        tree: &parsed.tree,
        lines: &parsed.lines,
    };
    let first = attempt(Config::GOFMT, source, Root::File(None), Stack::here(budget));
    (first, print_file(Config::GOFMT, source).ok())
}

/// Runs `work` on a thread with a stack of `size` bytes, where a deep
/// recursion would end the test, and within the limit of every test.
fn on_small_stack<W>(size: usize, work: W)
where
    W: FnOnce() + Send + 'static,
{
    limited(move || {
        let thread = thread::Builder::new().stack_size(size).spawn(work);
        thread.unwrap().join().unwrap();
    });
}

#[test]
fn deep_nesting_is_printed_on_a_larger_stack() {
    on_small_stack(1 << 20, || {
        let depth = 20_000;
        let nested = format!("{}1{}", "-(".repeat(depth), ")".repeat(depth));
        let src = format!("package p\n\nvar x = {nested}\n");
        let (first, whole) = both(src.as_bytes(), 256 << 10);
        assert_eq!(first, None, "the first attempt has room");
        assert_eq!(whole, Some(src.into_bytes()));
    });
}

#[test]
fn a_long_sum_takes_no_stack() {
    on_small_stack(1 << 20, || {
        // The tables of generated files are such sums.
        let src = format!("package p\n\nvar x = 1{}\n", " + 1".repeat(50_000));
        let (first, whole) = both(src.as_bytes(), 64 << 10);
        assert_eq!(first.as_deref(), Some(src.as_bytes()), "the first attempt");
        assert_eq!(whole, Some(src.into_bytes()));
    });
}

#[test]
fn deep_statements_are_printed_on_a_larger_stack() {
    on_small_stack(1 << 20, || {
        let depth = 2_000;
        let body = format!("{}x(){}", "if a {\n".repeat(depth), "\n}".repeat(depth));
        let src = format!("package p\nfunc f() {{\n{body}\n}}\n");
        let (first, whole) = both(src.as_bytes(), 256 << 10);
        assert_eq!(first, None, "the first attempt has room");
        // Each block is a tab deeper than the one around it.
        let line = |tabs: usize, text: &str| ["\t".repeat(tabs).as_str(), text, "\n"].concat();
        let opened: String = (1..=depth).map(|at| line(at, "if a {")).collect();
        let closed: String = (1..=depth).rev().map(|at| line(at, "}")).collect();
        let call = line(depth + 1, "x()");
        let want = format!("package p\n\nfunc f() {{\n{opened}{call}{closed}}}\n");
        assert_eq!(whole, Some(want.into_bytes()));
    });
}
