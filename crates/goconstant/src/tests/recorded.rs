//! The comparison with `go/constant` itself, on the programs that
//! `tools/gofixtures` records.

use std::time::Duration;

use gobig::{Float, Int, Mode, Rat, Rounding};
use gosyntax::token::Token;

use super::operator;
use crate::value::Repr;
use crate::{
    Kind, Misuse, Val, Value, binary_op, bit_len, bool_val, bytes, compare, denom, float32_val,
    float64_val, imag, int64_val, make_bool, make_float64, make_from_bytes, make_from_literal,
    make_imag, make_int64, make_string, make_uint64, make_unknown, num, real, shift, sign,
    string_val, to_complex, to_float, to_int, uint64_val, unary_op,
};

/// Go's answers for the programs of the gate.
const RECORDED: &[u8] = include_bytes!("recorded.tsv");

/// A value, or why Go panics instead.
type Outcome = Result<Value, Misuse>;

/// Bytes as one word of a program: the recorder's `escape`.
fn escape(bytes: &[u8]) -> String {
    let mut word = String::new();
    for &byte in bytes {
        if byte <= b' ' || byte >= 0x7f || byte == b'%' {
            word.push('%');
            word.push_str(&hexcode::encode(&[byte]));
        } else {
            word.push(char::from(byte));
        }
    }
    word
}

/// The bytes that a word stands for: the recorder's `unescape`.
fn unescape(word: &str) -> Option<Vec<u8>> {
    let mut pieces = word.split('%');
    let mut bytes = pieces.next()?.as_bytes().to_vec();
    for piece in pieces {
        let (digits, rest) = piece.split_at_checked(2)?;
        bytes.extend(hexcode::decode(digits)?);
        bytes.extend_from_slice(rest.as_bytes());
    }
    Some(bytes)
}

/// The value that a word makes which is not an operation. `None` is a
/// word that the recorder does not write.
fn made(name: &str, rest: &str) -> Option<Outcome> {
    let kind = match name {
        "int" => Token::Int,
        "float" => Token::Float,
        "imag" => Token::Imag,
        "char" => Token::Char,
        "string" => Token::String,
        "ident" => Token::Ident,
        _ => return Some(Ok(built(name, rest)?)),
    };
    Some(make_from_literal(&unescape(rest)?, kind))
}

/// The value that a word makes without a literal.
fn built(name: &str, rest: &str) -> Option<Value> {
    Some(match name {
        "unknown" => make_unknown(),
        "bool" => make_bool(rest == "1"),
        "str" => make_string(&unescape(rest)?),
        "i64" => make_int64(rest.parse().ok()?),
        "u64" => make_uint64(rest.parse().ok()?),
        "f64" => make_float64(f64::from_bits(u64::from_str_radix(rest, 16).ok()?)),
        "bytes" => make_from_bytes(&hexcode::decode(rest)?),
        "bigint" => Value::from(Int::parse(rest)?),
        "bigrat" => Value::from(Rat::parse(rest)?),
        "bigfloat" => {
            let (precision, text) = rest.split_once(':')?;
            let rounding = Rounding::new(precision.parse().ok()?, Mode::NearestEven);
            Value::from(Float::parse(text, rounding)?)
        }
        _ => return None,
    })
}

/// A function of one value, by its name in Go.
fn call(name: &str, x: &Value) -> Option<Outcome> {
    Some(match name {
        "ToInt" => Ok(to_int(x)),
        "ToFloat" => Ok(to_float(x)),
        "ToComplex" => Ok(to_complex(x)),
        "Real" => real(x),
        "Imag" => imag(x),
        "Num" => num(x),
        "Denom" => denom(x),
        "MakeImag" => make_imag(x),
        _ => return None,
    })
}

/// What one word of a program puts on the stack.
fn step(stack: &mut Vec<Value>, word: &str) -> Option<Outcome> {
    let (name, rest) = word.split_once(':').unwrap_or((word, ""));
    Some(match name {
        "unary" => {
            let (op, precision) = rest.split_once(':')?;
            unary_op(operator(op)?, &stack.pop()?, precision.parse().ok()?)
        }
        "binary" | "compare" => {
            let (y, x) = (stack.pop()?, stack.pop()?);
            if name == "binary" {
                binary_op(&x, operator(rest)?, &y)
            } else {
                compare(&x, operator(rest)?, &y).map(make_bool)
            }
        }
        "shift" => {
            let (op, count) = rest.split_once(':')?;
            shift(&stack.pop()?, operator(op)?, count.parse().ok()?)
        }
        "call" => call(rest, &stack.pop()?)?,
        "dup" => Ok(stack.last()?.clone()),
        _ => made(name, rest)?,
    })
}

/// The value that a program leaves on its stack, or the first misuse.
fn run(program: &str) -> Option<Outcome> {
    let mut stack = Vec::new();
    for word in program.split(' ') {
        match step(&mut stack, word)? {
            Ok(value) => stack.push(value),
            Err(misuse) => return Some(Err(misuse)),
        }
    }
    stack.pop().map(Ok)
}

/// The name of the Go type that holds a value, and for a complex value
/// those of its parts.
fn form(x: &Value) -> String {
    match &x.0 {
        Repr::Unknown => "unknownVal",
        Repr::Bool(_) => "boolVal",
        Repr::String(_) => "stringVal",
        Repr::Int64(_) => "int64Val",
        Repr::Int(_) => "intVal",
        Repr::Rat(_) => "ratVal",
        Repr::Float(_) => "floatVal",
        Repr::Complex(parts) => {
            return format!("complexVal({},{})", form(&parts.re), form(&parts.im));
        }
    }
    .to_owned()
}

/// The number of a kind in Go.
const fn kind(x: &Value) -> u8 {
    match x.kind() {
        Kind::Unknown => 0,
        Kind::Bool => 1,
        Kind::String => 2,
        Kind::Int => 3,
        Kind::Float => 4,
        Kind::Complex => 5,
    }
}

/// What an accessor answered, or `panic` where Go panics.
fn guarded<T>(answer: Result<T, Misuse>, show: impl Fn(T) -> String) -> String {
    answer.map_or_else(|_| "panic".to_owned(), show)
}

/// The numbers that the accessors give for a value.
fn nums(x: &Value) -> String {
    [
        guarded(sign(x), |sign| sign.to_string()),
        guarded(bit_len(x), |bits| bits.to_string()),
        guarded(int64_val(x), |(n, exact)| format!("{n},{exact}")),
        guarded(uint64_val(x), |(n, exact)| format!("{n},{exact}")),
        guarded(float32_val(x), |(float, exact)| {
            format!("{:08x},{exact}", float.to_bits())
        }),
        guarded(float64_val(x), |(float, exact)| {
            format!("{:016x},{exact}", float.to_bits())
        }),
    ]
    .join(" ")
}

/// What `Val` returns, as the recorder writes it.
fn held(x: &Value) -> String {
    match x.val() {
        Val::None => "nil".to_owned(),
        Val::Bool(truth) => format!("bool:{truth}"),
        Val::String(text) => format!("string:{}", escape(&text)),
        Val::Int64(small) => format!("int64:{small}"),
        Val::Int(big) => format!("Int:{big}"),
        Val::Rat(fraction) => format!("Rat:{fraction}"),
        Val::Float(float) => format!("Float:{}", float.exact_text()),
    }
}

/// What is observed of a value under the word `observed`.
fn observe(observed: &str, x: &Value) -> String {
    match observed {
        "value" => format!("{} {} {}", kind(x), form(x), x.exact_string()),
        "string" => x.to_string(),
        "nums" => nums(x),
        "misc" => [
            guarded(bool_val(x), |truth| truth.to_string()),
            guarded(string_val(x), |text| format!("s{}", escape(&text))),
            guarded(bytes(x), |bytes| format!("b{}", hexcode::encode(&bytes))),
            held(x),
        ]
        .join(" "),
        _ => format!("nothing to observe as {observed}"),
    }
}

/// What this crate answers for a record: what is observed of the result
/// of its program, `zero` for a division by zero, and `panic` for the
/// other misuse.
fn answer(input: &[u8]) -> String {
    let input = String::from_utf8_lossy(input);
    let (observed, program) = input.split_once(' ').unwrap_or((&input, ""));
    recorded::shorten(match run(program) {
        None => format!("cannot run {program}"),
        Some(Err(Misuse::DivisionByZero)) => "zero".to_owned(),
        Some(Err(Misuse::Undefined)) => "panic".to_owned(),
        Some(Ok(value)) => observe(observed, &value),
    })
}

/// How long the comparison of the gate may take. It takes a second,
/// and a wrong loop in arithmetic may never end.
const LIMIT: Duration = Duration::from_secs(30);

#[test]
fn the_recorded_answers_of_the_gate_agree() {
    let count = recorded::compare_within(LIMIT, RECORDED, answer).unwrap();
    assert!(count > 5000, "only {count} records");
}

#[test]
fn a_recorded_file_agrees() {
    recorded::compare_file("GOCONSTANT_FIXTURES", answer).unwrap();
}
