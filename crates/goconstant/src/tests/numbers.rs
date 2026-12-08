//! `TestNumbers`: literals that are written differently and stand for
//! the same number have the same value.

use gosyntax::token::Token;

use super::{literal, table};
use crate::{Kind, Value, binary_op, compare, make_unknown};

/// What a row of a table says its literal equals: `?` for the unknown
/// value, a quotient of two integers for a float, or a literal.
fn wanted(text: &str, kind: Token) -> Value {
    if text == "?" {
        return make_unknown();
    }
    let value = match text.split_once('/') {
        Some((n, d)) if kind == Token::Float => {
            let (n, d) = (literal(n, Token::Int), literal(d, Token::Int));
            binary_op(&n, Token::Quo, &d).unwrap()
        }
        _ => literal(text, kind),
    };
    assert_ne!(value.kind(), Kind::Unknown, "invalid test case: {text}");
    value
}

/// Checks the rows of the table `name`, whose literals are of `kind`.
fn check(name: &str, kind: Token) {
    for row in table(name) {
        let (left, right) = row.split_once(" = ").unwrap();
        let (x, y) = (literal(left, kind), wanted(right, kind));
        assert_eq!(x.kind(), y.kind(), "{row}: kind");
        if y.kind() != Kind::Unknown {
            assert_eq!(compare(&x, Token::Eql, &y), Ok(true), "{row}: {x} != {y}");
        }
    }
}

#[test]
fn literals_of_the_same_number_have_the_same_value() {
    check("intTests", Token::Int);
    check("floatTests", Token::Float);
    check("imagTests", Token::Imag);
}
