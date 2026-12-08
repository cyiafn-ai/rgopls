//! A constant value and the forms it is kept in: Go's `Value` and the
//! rules of `makeInt`, `makeRat` and `makeFloat`.

use std::sync::Arc;

use gobig::{Float, Int, Mode, Rat, Rounding};

use crate::text::Text;

/// How a float is rounded: to the 512 bits of Go's `prec`.
pub const ROUNDING: Rounding = Rounding::new(512, Mode::NearestEven);

/// Go's `maxExp`: a fraction is kept while its parts have fewer bits
/// than this, and a float is turned into one while its exponent is
/// within it.
const MAX_EXPONENT: u32 = 4 << 10;

/// What kind of value a [`Value`] is: Go's `Kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A value that is not known, because of an error.
    Unknown,
    /// `true` or `false`.
    Bool,
    /// A string.
    String,
    /// An integer of any size.
    Int,
    /// A fraction or a float.
    Float,
    /// A complex number.
    Complex,
}

/// The value of a Go constant: Go's `Value`.
///
/// A clone shares the number or the string, so it is cheap.
#[derive(Clone, Debug)]
pub struct Value(pub(crate) Repr);

/// The forms of a value. An integer is `Int64` whenever it fits, and a
/// `Float` is finite and not a negative zero.
#[derive(Clone, Debug)]
pub enum Repr {
    Unknown,
    Bool(bool),
    String(Arc<Text>),
    Int64(i64),
    Int(Arc<Int>),
    Rat(Arc<Rat>),
    Float(Arc<Float>),
    Complex(Arc<Parts>),
}

/// The two parts of a complex value, each an integer, a fraction or a
/// float.
#[derive(Debug)]
pub struct Parts {
    pub re: Value,
    pub im: Value,
}

/// What a value is to an operation on the parts of a complex number.
pub enum Class<'a> {
    /// The unknown value.
    Unknown,
    /// An integer, a fraction or a float.
    Real,
    /// A complex number.
    Complex(&'a Parts),
    /// A boolean or a string.
    Other,
}

/// What a [`Value`] holds, as Go's `Val` returns it.
#[derive(Clone, Debug)]
pub enum Val<'a> {
    /// The value is unknown or complex.
    None,
    /// A boolean.
    Bool(bool),
    /// The bytes of a string.
    String(Arc<[u8]>),
    /// An integer that fits 64 bits.
    Int64(i64),
    /// An integer that does not.
    Int(&'a Int),
    /// A fraction.
    Rat(&'a Rat),
    /// A float, where a fraction would be too large.
    Float(&'a Float),
}

impl Value {
    /// The kind of the value.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self.0 {
            Repr::Unknown => Kind::Unknown,
            Repr::Bool(_) => Kind::Bool,
            Repr::String(_) => Kind::String,
            Repr::Int64(_) | Repr::Int(_) => Kind::Int,
            Repr::Rat(_) | Repr::Float(_) => Kind::Float,
            Repr::Complex(_) => Kind::Complex,
        }
    }

    /// What the value is to an operation on the parts of a complex
    /// number.
    pub(crate) fn class(&self) -> Class<'_> {
        match &self.0 {
            Repr::Unknown => Class::Unknown,
            Repr::Int64(_) | Repr::Int(_) | Repr::Rat(_) | Repr::Float(_) => Class::Real,
            Repr::Complex(parts) => Class::Complex(parts),
            Repr::Bool(_) | Repr::String(_) => Class::Other,
        }
    }

    /// What the value holds: Go's `Val`.
    #[must_use]
    pub fn val(&self) -> Val<'_> {
        match &self.0 {
            Repr::Unknown | Repr::Complex(_) => Val::None,
            Repr::Bool(truth) => Val::Bool(*truth),
            Repr::String(text) => Val::String(text.bytes()),
            Repr::Int64(small) => Val::Int64(*small),
            Repr::Int(big) => Val::Int(big),
            Repr::Rat(fraction) => Val::Rat(fraction),
            Repr::Float(float) => Val::Float(float),
        }
    }

    /// The exact text of the value: Go's `ExactString`. A fraction is
    /// `a/b` and a float is hexadecimal with a binary exponent.
    #[must_use]
    pub fn exact_string(&self) -> String {
        crate::show::exact(self)
    }
}

/// The unknown value: Go's `MakeUnknown`.
#[must_use]
pub const fn make_unknown() -> Value {
    Value(Repr::Unknown)
}

/// The integer `small`: Go's `MakeInt64`.
#[must_use]
pub const fn make_int64(small: i64) -> Value {
    Value(Repr::Int64(small))
}

/// The boolean `truth`: Go's `MakeBool`.
#[must_use]
pub const fn make_bool(truth: bool) -> Value {
    Value(Repr::Bool(truth))
}

/// The integer `value`: Go's `MakeUint64`.
#[must_use]
pub fn make_uint64(value: u64) -> Value {
    make_int(Int::from(value))
}

/// The fraction that the float `value` is exactly, and the unknown
/// value for an infinity and for what is not a number: Go's
/// `MakeFloat64`. A negative zero is zero.
#[must_use]
pub fn make_float64(value: f64) -> Value {
    Rat::from_f64(value).map_or_else(make_unknown, fraction)
}

/// The string of `bytes`: Go's `MakeString`.
#[must_use]
pub fn make_string(bytes: &[u8]) -> Value {
    Value(Repr::String(Arc::new(Text::new(bytes))))
}

/// The value of an integer: Go's `makeInt`.
pub fn make_int(value: Int) -> Value {
    if value.is_i64() {
        make_int64(value.to_i64())
    } else {
        Value(Repr::Int(Arc::new(value)))
    }
}

/// A fraction as it is, whatever its size.
pub fn fraction(value: Rat) -> Value {
    Value(Repr::Rat(Arc::new(value)))
}

/// A float as it is, which is finite and not a negative zero.
pub fn float(value: Float) -> Value {
    Value(Repr::Float(Arc::new(value)))
}

/// The value of a fraction: Go's `makeRat`. It becomes a float once a
/// part of it is too large.
pub fn make_rat(value: Rat) -> Value {
    if small_int(value.num()) && small_int(value.denom()) {
        fraction(value)
    } else {
        float(Float::from_rat(&value, ROUNDING))
    }
}

/// The value of a float: Go's `makeFloat`. A negative zero is zero and
/// an infinity is unknown.
pub fn make_float(value: Float) -> Value {
    if value.sign() == 0 {
        float(Float::default())
    } else if value.is_inf() {
        make_unknown()
    } else {
        float(value)
    }
}

/// The complex value of two parts: Go's `makeComplex`.
pub fn make_complex(re: Value, im: Value) -> Value {
    if matches!(re.0, Repr::Unknown) || matches!(im.0, Repr::Unknown) {
        return make_unknown();
    }
    Value(Repr::Complex(Arc::new(Parts { re, im })))
}

/// Whether an integer is small enough to be a part of a fraction: Go's
/// `smallInt`.
pub fn small_int(value: &Int) -> bool {
    u32::try_from(value.bit_len()).is_ok_and(|bits| bits < MAX_EXPONENT)
}

/// Whether a float is near enough to one to be a fraction: Go's
/// `smallFloat`.
pub fn small_float(value: &Float) -> bool {
    !value.is_inf() && value.exponent().unsigned_abs() < MAX_EXPONENT
}

impl From<bool> for Value {
    fn from(truth: bool) -> Self {
        make_bool(truth)
    }
}

impl From<i64> for Value {
    fn from(small: i64) -> Self {
        make_int64(small)
    }
}

impl From<Int> for Value {
    /// Go's `Make` of a `*big.Int`.
    fn from(value: Int) -> Self {
        make_int(value)
    }
}

impl From<Rat> for Value {
    /// Go's `Make` of a `*big.Rat`.
    fn from(value: Rat) -> Self {
        make_rat(value)
    }
}

impl From<Float> for Value {
    /// Go's `Make` of a `*big.Float`.
    fn from(value: Float) -> Self {
        make_float(value)
    }
}
