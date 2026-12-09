//! The package against Go's `go/build/constraint`: what a Go program
//! records for the lines of Go's own tests and for random lines.

use std::fmt::Write as _;
use std::thread;

use gosyntax::literal::quote;

use super::{Expr, ParseError, Truth, is_go_build, is_plus_build, parse, parse_start};

/// Go's answers for the string literals of its tests, each alone and as
/// the expression of a `//go:build` and of a `// +build` line, and for
/// more lines that `tools/gofixtures` lists.
const SEEDS: &[u8] = include_bytes!("seeds.tsv");

/// A slice as Go's `%q` verb writes a slice of strings.
fn quoted<T: AsRef<str>>(list: &[T]) -> String {
    let each = list.iter().map(|text| quote(text.as_ref()));
    format!("[{}]", each.collect::<Vec<String>>().join(" "))
}

/// Whether the tag is set in one of the four choices of tags that the
/// recorder evaluates an expression for.
fn is_set(tag: &str, choice: usize) -> bool {
    let first = usize::from(tag.as_bytes()[0]);
    (tag.len() + first + choice).is_multiple_of(2) || (choice == 3 && tag.starts_with("go"))
}

fn describe(expr: &Expr) -> String {
    let mut out = format!("expr {expr}\n");
    match expr.plus_build_lines() {
        Ok(lines) => writeln!(out, "lines {}", quoted(&lines)).unwrap(),
        Err(error) => writeln!(out, "lines error {error}").unwrap(),
    }
    writeln!(out, "version {}", quote(&expr.go_version())).unwrap();
    for choice in 0..4 {
        let mut asked = Vec::new();
        let holds = expr.eval(|tag| {
            asked.push(tag.to_owned());
            is_set(tag, choice)
        });
        write!(out, "eval {holds}").unwrap();
        if choice == 0 {
            write!(out, " {}", quoted(&asked)).unwrap();
        }
        out.push('\n');
    }
    out
}

fn failure(error: &ParseError) -> String {
    match error {
        ParseError::Syntax(syntax) => {
            format!("syntax error at {}: {}\n", syntax.offset, syntax.message)
        }
        ParseError::NotConstraint | ParseError::TooComplex => format!("error: {error}\n"),
    }
}

/// The `&&` of the expressions of `lines`, as gofmt joins the `// +build`
/// lines of a file.
fn all_of(lines: &[u8]) -> Result<Expr, ParseError> {
    let mut all: Option<Expr> = None;
    for line in lines.split(|&byte| byte == b'\n') {
        let expr = parse(line)?;
        all = Some(match all {
            Some(all) => all.and(&expr),
            None => expr,
        });
    }
    all.ok_or(ParseError::NotConstraint)
}

fn answer(input: &[u8]) -> String {
    if let Some(lines) = input.strip_prefix(b"&") {
        return all_of(lines).map_or_else(|error| failure(&error), |expr| describe(&expr));
    }
    let parsed = parse(input);
    let mut rest = parsed.as_ref().map_or_else(failure, describe);
    // What Go returns beside an error.
    if let Some(start) = parse_start(input).filter(|_| parsed.is_err()) {
        writeln!(rest, "start {start}").unwrap();
    }
    format!("{} {}\n{rest}", is_go_build(input), is_plus_build(input))
}

#[test]
fn the_seeds_come_out_as_go_answers() {
    assert_eq!(recorded::compare(SEEDS, answer), Ok(864));
}

#[test]
fn fixtures_agree_with_go() {
    let count = recorded::compare_file("BUILDCONSTRAINT_FIXTURES", answer).unwrap();
    assert!(count.is_none_or(|count| count >= 100_000), "{count:?}");
}

#[test]
fn the_largest_expression_parses_on_a_small_stack() {
    // Go allows 1,000 operands, so 999 nested parentheses.
    let line = format!("//go:build {}a{}", "(".repeat(999), ")".repeat(999));
    let parsed = thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(move || parse(line.as_bytes()).map(|expr| expr.to_string()))
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(parsed.as_deref(), Ok("a"));
}

#[test]
fn many_plus_build_lines_join_without_deep_recursion() {
    // gofmt joins every `// +build` line of a file with `&&`.
    let count = 200_000;
    let mut all = parse(b"// +build a").unwrap();
    let next = parse(b"// +build !b").unwrap();
    for _ in 1..count {
        all = all.and(&next);
    }
    let text = all.to_string();
    assert_eq!(
        text.len(),
        1 + (count - 1) * " && !b".len(),
        "printed length"
    );
    let lines = all.plus_build_lines().unwrap();
    assert_eq!(lines.len(), 1, "lines");
    assert!(
        lines[0].starts_with("// +build a,!b,!b,"),
        "start of the line"
    );
    assert!(!all.eval(|tag| tag == "b"), "b is set");
    assert!(all.eval(|tag| tag == "a"), "only a is set");
    assert_eq!(all.go_version(), "", "version");
}

/// A logic of three values, as a Go program has one that asks what a
/// constraint comes to while some tags are not known: the least of
/// two for `&&`, the greatest for `||`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Known {
    No,
    #[default]
    Maybe,
    Yes,
}

impl Truth for Known {
    fn not(self) -> Self {
        match self {
            Self::No => Self::Yes,
            Self::Maybe => Self::Maybe,
            Self::Yes => Self::No,
        }
    }

    fn and(self, other: Self) -> Self {
        self.min(other)
    }

    fn or(self, other: Self) -> Self {
        self.max(other)
    }
}

/// A constraint is worked out in any logic, node by node.
#[test]
fn a_constraint_is_worked_out_in_three_values() {
    let cases = [
        ("//go:build a", Known::Yes),
        ("//go:build !a", Known::No),
        ("//go:build x", Known::Maybe),
        ("//go:build !x", Known::Maybe),
        ("//go:build a && x", Known::Maybe),
        ("//go:build !a && x", Known::No),
        ("//go:build a || x", Known::Yes),
        ("//go:build !a || x", Known::Maybe),
        ("//go:build !(a && x) || !a", Known::Maybe),
        ("// +build a,x !a", Known::Maybe),
    ];
    for (line, value) in cases {
        let expr = parse(line.as_bytes()).unwrap();
        let of = |tag: &str| if tag == "a" { Known::Yes } else { Known::Maybe };
        assert_eq!(expr.eval_as(of), value, "{line}");
    }
}
