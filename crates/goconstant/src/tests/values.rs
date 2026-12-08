//! `TestFractions`, `TestBytes`, `TestUnknown`, `TestMakeFloat64`,
//! `TestMake` and `TestBitLen`.

use gobig::{Float, Int, Rat};
use gosyntax::token::Token;

use super::{eql, literal, table, val};
use crate::{
    Kind, Val, Value, binary_op, bit_len, bytes, compare, denom, float64_val, make_bool,
    make_float64, make_from_bytes, make_imag, make_int64, make_string, make_unknown, num, sign,
};

#[test]
fn a_number_is_the_quotient_of_its_parts() {
    for text in table("fracTests") {
        let x = val(text);
        let quotient = binary_op(&num(&x).unwrap(), Token::Quo, &denom(&x).unwrap()).unwrap();
        assert_eq!(quotient.to_string(), x.to_string(), "{text}");
    }
}

#[test]
fn an_integer_is_made_from_its_bytes_again() {
    for text in table("bytesTests") {
        let x = val(text);
        let bytes = bytes(&x).unwrap();
        if sign(&x) == Ok(0) {
            assert_eq!(bytes, b"", "{text}");
        }
        assert_ne!(bytes.last(), Some(&0), "{text}: a zero byte at the top");
        assert!(eql(&make_from_bytes(&bytes), &x), "{text}: {bytes:?}");
    }
}

#[test]
fn an_operation_on_the_unknown_value_is_unknown() {
    let unknown = make_unknown();
    let values = [
        unknown.clone(),
        // `+` is not defined for a boolean, and is never looked at.
        make_bool(false),
        make_string(b""),
        make_int64(1),
        literal("''", Token::Char),
        literal("-1234567890123456789012345678901234567890", Token::Int),
        make_float64(1.2),
        make_imag(&make_float64(1.2)).unwrap(),
    ];
    for value in &values {
        for (x, y) in [(value, &unknown), (&unknown, value)] {
            let sum = binary_op(x, Token::Add, y).unwrap();
            assert_eq!(sum.kind(), Kind::Unknown, "{x} + {y}");
            assert_eq!(compare(x, Token::Eql, y), Ok(false), "{x} == {y}");
            assert_eq!(compare(x, Token::Neq, y), Ok(false), "{x} != {y}");
        }
    }
}

#[test]
fn a_float_of_a_machine_is_a_value_exactly() {
    let floats = [
        -f64::from(f32::MAX),
        -10.0,
        -0.5,
        -0.0,
        0.0,
        1.0,
        10.0,
        123_456_789.876_543_21e-23,
        1e10,
        f64::MAX,
    ];
    for float in floats {
        let value = make_float64(float);
        assert_eq!(value.kind(), Kind::Float, "{float}");
        // A negative zero is zero.
        let (got, exact) = float64_val(&value).unwrap();
        assert!(exact, "{float}");
        assert_eq!(got.to_bits(), (float + 0.0).to_bits(), "{float}");
    }
    for infinite in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        assert_eq!(make_float64(infinite).kind(), Kind::Unknown);
    }
}

/// The kind of a value and what it holds, as text.
fn held(value: &Value) -> (Kind, String) {
    let held = match value.val() {
        Val::None => "none".to_owned(),
        Val::Bool(truth) => format!("bool {truth}"),
        Val::String(bytes) => format!("string {}", bytes.escape_ascii()),
        Val::Int64(small) => format!("int64 {small}"),
        Val::Int(big) => format!("big.Int {big}"),
        Val::Rat(exact) => format!("big.Rat {exact}"),
        Val::Float(float) => format!("big.Float {}", float.exact_text()),
    };
    (value.kind(), held)
}

#[test]
fn a_value_made_of_a_number_holds_it_in_its_smallest_form() {
    let two_to = |bits| Int::from(1_i64).shl(bits);
    let rows = [
        (Value::from(false), Kind::Bool, "bool false"),
        (make_string(b"hello"), Kind::String, "string hello"),
        (Value::from(1_i64), Kind::Int, "int64 1"),
        (Value::from(Int::from(10_i64)), Kind::Int, "int64 10"),
        (
            Value::from(two_to(62)),
            Kind::Int,
            "int64 4611686018427387904",
        ),
        (
            Value::from(two_to(63)),
            Kind::Int,
            "big.Int 9223372036854775808",
        ),
        (Value::from(Float::from(0)), Kind::Float, "big.Float 0"),
        (
            Value::from(Float::from(0).neg()),
            Kind::Float,
            "big.Float 0",
        ),
        (
            Value::from(Float::from(2)),
            Kind::Float,
            "big.Float 0x.8p+2",
        ),
        (
            Value::from(Rat::new(1, 3).unwrap()),
            Kind::Float,
            "big.Rat 1/3",
        ),
        (make_unknown(), Kind::Unknown, "none"),
    ];
    for (value, kind, want) in rows {
        assert_eq!(held(&value), (kind, want.to_owned()));
    }
}

#[test]
fn an_integer_knows_its_length_in_bits() {
    let rows = [
        (0, 0),
        (1, 1),
        (-16, 5),
        (1 << 61, 62),
        (1 << 62, 63),
        (-1 << 62, 63),
        (i64::MIN, 64),
    ];
    for (value, want) in rows {
        assert_eq!(bit_len(&make_int64(value)), Ok(want), "{value}");
    }
}
