//! The cases of `expr/`: the text of an expression, as an error of
//! the checker shows it.

use std::error::Error;
use std::hint::black_box;

use gosyntax::parser::{Mode, parse_expr};
use gotypes::expr_string;
use stopwatch::report;

/// How deep the last case is nested.
const DEEP: usize = 1000;

/// The cases that write an expression. Each prints the length of the
/// text.
pub fn writing_exprs() -> Result<(), Box<dyn Error>> {
    let deep = format!("{}x{}", "(".repeat(DEEP), ")".repeat(DEEP));
    let chain = format!("x{}", " + \"a\"".repeat(DEEP));
    let cases = [
        ("expr/name", "x"),
        ("expr/call", "f(a, b.c[i], x + y*z, s...)"),
        (
            "expr/literal",
            "func(a, b int, c ...string) (n int, err error) { return }",
        ),
        (
            "expr/type",
            "map[string][]struct{a, b int; c chan<- func(x T) error}",
        ),
        ("expr/deep", &deep),
        ("expr/chain", &chain),
    ];
    for (name, src) in cases {
        let parsed = parse_expr(src.as_bytes(), Mode::NONE);
        if !parsed.errors.is_empty() {
            return Err(format!("{name} does not parse").into());
        }
        report(name, || {
            expr_string(black_box(&parsed.tree), src.as_bytes(), parsed.expr).len()
        })?;
    }
    Ok(())
}
