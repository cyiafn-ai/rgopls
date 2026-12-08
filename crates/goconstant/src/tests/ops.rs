//! `TestOps`: the table of operations and their results.

use gosyntax::token::Token;

use super::{eql, operator, table, val};
use crate::{
    Misuse, Value, binary_op, compare, make_bool, make_string, shift, uint64_val, unary_op,
};

/// What Go's runtime says of an integer division by zero, in the row
/// for `%`. Upstream notes that it should be what `/` says; here it is.
const RUNTIME: &str = "\"runtime_error:_integer_divide_by_zero\"";

/// The result of an operation: upstream's `doOp`. Where Go panics, the
/// result is the message as a string.
fn apply(x: Option<&Value>, op: Token, y: &Value) -> Value {
    let comparison = [
        Token::Eql,
        Token::Neq,
        Token::Lss,
        Token::Leq,
        Token::Gtr,
        Token::Geq,
    ];
    let result = match x {
        None => unary_op(op, y, 0),
        Some(x) if comparison.contains(&op) => compare(x, op, y).map(make_bool),
        Some(x) if op == Token::Shl || op == Token::Shr => shifted(x, op, y),
        Some(x) => binary_op(x, op, y),
    };
    result.unwrap_or_else(|misuse| make_string(misuse.to_string().as_bytes()))
}

/// `x` shifted by the integer `y`.
fn shifted(x: &Value, op: Token, y: &Value) -> Result<Value, Misuse> {
    let (count, _) = uint64_val(y)?;
    shift(x, op, usize::try_from(count).or(Err(Misuse::Undefined))?)
}

#[test]
fn operations_give_the_results_of_the_table() {
    for row in table("opTests") {
        let words: Vec<&str> = row.split(' ').collect();
        let (x, rest) = match words.as_slice() {
            [op, y, _, want] => (None, [*op, *y, *want]),
            [x, op, y, _, want] => (Some(val(x)), [*op, *y, *want]),
            _ => panic!("invalid test case: {row}"),
        };
        let [op, y, want] = rest;
        let op = operator(op).unwrap();
        let want = if want == RUNTIME {
            "\"division_by_zero\""
        } else {
            want
        };
        let got = apply(x.as_ref(), op, &val(y));
        assert!(eql(&got, &val(want)), "{row}: got {got}");
    }
}
