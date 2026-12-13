//! Constants and the types that can hold them: Go's `const.go`.

use goconstant::{
    Kind, Value, binary_op, bit_len, float32_val, float64_val, imag, int64_val, make_float64,
    make_imag, make_unknown, real, sign, string_len, to_complex, to_float, to_int,
};
use gosyntax::ast::{ExprId, Pos, Tree};
use gosyntax::token::Token;
use gotypes::{Basic, Info, Type, TypeId, is_typed};

use crate::ask::{is_basic, under};
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::operand::{Operand, operand_text, type_text};
use crate::report::{at, error, span_of};

/// The most bits an untyped integer constant may have.
const PRECISION: usize = 512;

/// The most bytes a string constant may have: the largest symbol of
/// Go's linker.
const LONGEST_STRING: usize = 2_000_000_000;

/// What Go calls the operation of the expression `e` where its result
/// overflows, and nothing for the others: Go's `opName`.
fn op_name(tree: &Tree, e: Option<ExprId>) -> &'static str {
    let binary = [
        (Token::Add, "addition "),
        (Token::Sub, "subtraction "),
        (Token::Xor, "bitwise XOR "),
        (Token::Mul, "multiplication "),
        (Token::Shl, "shift "),
    ];
    match e.map(kind) {
        Some(Built::Binary(id)) => {
            let op = tree.get(id).op;
            let named = binary.iter().find(|(token, _)| *token == op);
            named.map_or("", |(_, name)| name)
        }
        Some(Built::Unary(id)) if tree.get(id).op == Token::Xor => "bitwise complement ",
        Some(_) | None => "",
    }
}

/// The value `x` as a `float32` or a `float64` would hold it, and
/// none if it is too large for one: Go's `roundFloat32` and
/// `roundFloat64`.
fn round_float(x: &Value, single: bool) -> Option<Value> {
    let rounded = if single {
        f64::from(float32_val(x).ok()?.0)
    } else {
        float64_val(x).ok()?.0
    };
    rounded.is_finite().then(|| make_float64(rounded))
}

/// Whether the integer `x` fits `bits` bits, with a sign bit among
/// them if `signed`.
fn fits_bits(x: &Value, bits: u32, signed: bool) -> bool {
    if let Ok((small, true)) = int64_val(x) {
        let small = i128::from(small);
        let (lowest, highest) = if signed {
            (-(1_i128 << (bits - 1)), (1_i128 << (bits - 1)) - 1)
        } else {
            (0, (1_i128 << bits) - 1)
        };
        return lowest <= small && small <= highest;
    }
    let wide = usize::try_from(bits).unwrap_or(0);
    !signed && sign(x).is_ok_and(|sign| sign >= 0) && bit_len(x).is_ok_and(|len| len <= wide)
}

/// How many bits the integer type `typ` has.
fn bits_of(check: &Checker<'_>, typ: Basic) -> u32 {
    let bytes = check.conf.sizes.sizeof(check.store, typ.id()).unwrap_or(8);
    u32::try_from(bytes.saturating_mul(8))
        .unwrap_or(64)
        .clamp(8, 64)
}

/// The value `x` as the basic type `typ` holds it: Go's
/// `representableConst` with rounding.
///
/// An integer type takes the value as an integer, a float type
/// rounds it, and the unknown value fits everything. Where the
/// type cannot hold the value, the error carries what Go has
/// already written to the caller's value by then: the whole
/// number that is out of the range of an integer type.
pub fn representable_const(
    check: &Checker<'_>,
    x: &Value,
    typ: Basic,
) -> Result<Value, Option<Value>> {
    if x.kind() == Kind::Unknown {
        return Ok(x.clone());
    }
    let info = typ.info();
    let untyped = info.any(Info::UNTYPED);
    if info.any(Info::INTEGER) {
        let whole = to_int(x);
        let signed = !info.any(Info::UNSIGNED);
        if whole.kind() != Kind::Int {
            Err(None)
        } else if untyped || fits_bits(&whole, bits_of(check, typ), signed) {
            Ok(whole)
        } else {
            Err(Some(whole))
        }
    } else {
        unrounded(x, typ).ok_or(None)
    }
}

/// [`representable_const`] for a type `typ` that is no
/// integer type.
fn unrounded(x: &Value, typ: Basic) -> Option<Value> {
    let info = typ.info();
    let untyped = info.any(Info::UNTYPED);
    if info.any(Info::FLOAT) {
        let float = to_float(x);
        if float.kind() != Kind::Float {
            None
        } else if untyped {
            Some(x.clone())
        } else {
            round_float(&float, typ.kind() == Basic::Float32)
        }
    } else if info.any(Info::COMPLEX) {
        let complex = to_complex(x);
        if complex.kind() != Kind::Complex {
            None
        } else if untyped {
            Some(x.clone())
        } else {
            let single = typ.kind() == Basic::Complex64;
            let re = round_float(&real(&complex).ok()?, single)?;
            let im = round_float(&imag(&complex).ok()?, single)?;
            binary_op(&re, Token::Add, &make_imag(&im).ok()?).ok()
        }
    } else {
        let kind = if info.any(Info::STRING) {
            Kind::String
        } else {
            Kind::Bool
        };
        (info.any(Info::STRING.or(Info::BOOLEAN)) && x.kind() == kind).then(|| x.clone())
    }
}

/// The value of the constant `x` in the basic type `typ`, or the
/// code of the error for a value the type cannot hold: Go's
/// `representation`.
pub fn representation(check: &mut Checker<'_>, x: &Operand, typ: Basic) -> Result<Value, Code> {
    representable_const(check, &x.val, typ).map_err(|_whole| {
        let mut from = |info| is_basic(check.store, x.typ, info);
        if !from(Info::NUMERIC) || !typ.info().any(Info::NUMERIC) {
            Code::InvalidConstVal
        } else if !from(Info::INTEGER) && typ.info().any(Info::INTEGER) {
            Code::TruncatedFloat
        } else {
            Code::NumericOverflow
        }
    })
}

/// Makes the constant `x` a value of the basic type `typ`, with
/// Go's error if the type cannot hold it: Go's `representable`.
pub fn representable(check: &mut Checker<'_>, x: &mut Operand, typ: Basic) {
    match representation(check, x, typ) {
        Ok(val) => x.val = val,
        Err(code) => {
            invalid_conversion(check, code, x, typ.id());
            x.invalidate();
        }
    }
}

/// Reports that `x` cannot become a value of the type `target`:
/// Go's `invalidConversion`.
pub fn invalid_conversion(check: &mut Checker<'_>, code: Code, x: &Operand, target: TypeId) {
    let (x_text, target) = (operand_text(check, x), type_text(check, target));
    let msg = if code == Code::TruncatedFloat {
        format!("{x_text} truncated to {target}")
    } else if code == Code::NumericOverflow {
        format!("{x_text} overflows {target}")
    } else {
        format!("cannot convert {x_text} to type {target}")
    };
    error(check, span_of(check, x), code, msg);
}

/// Reports a constant `x` that an operation made too large, at
/// the operator at `op_pos`: Go's `overflow`.
///
/// A typed constant must fit its type. An untyped integer may have
/// 512 bits and a string two billion bytes.
pub fn overflow(check: &mut Checker<'_>, x: &mut Operand, op_pos: Pos) {
    let at = at(check, op_pos);
    let code = Code::InvalidConstVal;
    if x.val.kind() == Kind::Unknown {
        let msg = "constant result is not representable";
        error(check, at, code, msg.to_owned());
        return;
    }
    if is_typed(check.store, x.typ) {
        let under = under(check.store, x.typ).map(|under| check.store.types.get(under));
        if let Some(Type::Basic(basic)) = under {
            representable(check, x, basic);
        }
        return;
    }
    let msg = if x.val.kind() == Kind::Int && bit_len(&x.val).is_ok_and(|len| len > PRECISION) {
        format!("constant {}overflow", op_name(check.tree(), x.expr))
    } else if let Some(len) = string_len(&x.val).ok().filter(|&len| len > LONGEST_STRING) {
        format!("constant string too long ({len} bytes > {LONGEST_STRING} bytes)")
    } else {
        return;
    };
    error(check, at, code, msg);
    x.val = make_unknown();
}
