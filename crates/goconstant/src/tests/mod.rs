//! The tests of Go's `go/constant`, from its `value_test.go`, and the
//! comparison with `go/constant` itself on recorded operations.

use gosyntax::token::Token;

use crate::{Kind, Value, binary_op, compare, make_bool, make_from_literal, make_unknown};

mod numbers;
mod ops;
mod recorded;
mod strings;
mod values;

/// Upstream's tests, which the tables are read from.
const UPSTREAM: &str = include_str!("../../../../third_party/go/src/go/constant/value_test.go");

/// The strings of the table `name` in upstream's tests: one to a line,
/// in back quotes or in double quotes without escapes.
fn table(name: &str) -> Vec<&'static str> {
    let start = format!("var {name} = []string{{\n");
    let (_, rest) = UPSTREAM.split_once(&start).unwrap();
    let (rows, _) = rest.split_once("\n}\n").unwrap();
    let text = |line: &'static str| {
        let quote = line
            .trim_start()
            .chars()
            .next()
            .filter(|&quote| quote == '`' || quote == '"')?;
        let (_, rest) = line.split_once(quote)?;
        let (text, _) = rest.split_once(quote)?;
        Some(text)
    };
    rows.lines().filter_map(text).collect()
}

/// The tokens that the operations take: those of upstream's `optab`,
/// and `/=`, `&&` and `||`.
const OPERATORS: [Token; 21] = [
    Token::Not,
    Token::Add,
    Token::Sub,
    Token::Mul,
    Token::Quo,
    Token::QuoAssign,
    Token::Rem,
    Token::Shl,
    Token::Shr,
    Token::And,
    Token::Or,
    Token::Xor,
    Token::AndNot,
    Token::Land,
    Token::Lor,
    Token::Eql,
    Token::Neq,
    Token::Lss,
    Token::Leq,
    Token::Gtr,
    Token::Geq,
];

/// The operator that is written `text`.
fn operator(text: &str) -> Option<Token> {
    OPERATORS.into_iter().find(|token| token.as_str() == text)
}

/// The value that `literal` and `kind` stand for.
fn literal(literal: &str, kind: Token) -> Value {
    make_from_literal(literal.as_bytes(), kind).unwrap()
}

/// The value that a text of the tables stands for: upstream's `val`.
/// `?` is the unknown value, `a/b` a fraction of two integers, and a
/// `_` in a string a space.
fn val(text: &str) -> Value {
    match text {
        "" | "?" => return make_unknown(),
        "true" => return make_bool(true),
        "false" => return make_bool(false),
        _ => {}
    }
    if let Some((a, b)) = text.split_once('/') {
        let (a, b) = (literal(a, Token::Int), literal(b, Token::Int));
        return binary_op(&a, Token::Quo, &b).unwrap();
    }
    if text.starts_with(['"', '`']) {
        literal(&text.replace('_', " "), Token::String)
    } else if text.starts_with('\'') {
        literal(text, Token::Char)
    } else if text.ends_with('i') {
        literal(text, Token::Imag)
    } else if !text.starts_with("0x") && text.contains(['.', '/', 'e', 'E']) {
        literal(text, Token::Float)
    } else {
        literal(text, Token::Int)
    }
}

/// Whether two values are both unknown or equal: upstream's `eql`.
fn eql(x: &Value, y: &Value) -> bool {
    let unknown = [x.kind() == Kind::Unknown, y.kind() == Kind::Unknown];
    if unknown.contains(&true) {
        return unknown == [true, true];
    }
    compare(x, Token::Eql, y).unwrap()
}

#[test]
fn the_tables_of_upstream_are_found() {
    let counts = [
        "intTests",
        "floatTests",
        "imagTests",
        "opTests",
        "fracTests",
        "bytesTests",
    ]
    .map(|name| table(name).len());
    assert_eq!(counts, [28, 36, 12, 105, 9, 4]);
}
