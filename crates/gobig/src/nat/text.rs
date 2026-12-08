//! Reading a number from text and writing it as text: the parts of
//! Go's `natconv.go` that reading a Go literal and printing a constant
//! need.

use std::fmt;

use super::{Divisor, mul_add_word, trim};

/// A natural number read from the start of a text.
#[derive(Debug)]
pub struct Scanned {
    /// The number, read as if it had no point.
    pub value: Vec<u64>,
    /// The base its start chose: 2, 8, 10 or 16.
    pub base: u32,
    /// How many digits there are after the point.
    pub fraction: i64,
}

/// What the scan remembers of the byte before: Go's `prev`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    Digit,
    Separator,
    Other,
}

/// The digits of one word's worth of text, collected before they are
/// added to the number.
struct Group {
    base: u32,
    digits: u64,
    count: u32,
    /// How many digits fill a group.
    full: u32,
}

/// How many digits of each base fit in a word.
const fn digits_per_word(base: u32) -> u32 {
    match base {
        2 => 64,
        8 => 21,
        16 => 16,
        _ => 19,
    }
}

impl Group {
    const fn new(base: u32) -> Self {
        Self {
            base,
            digits: 0,
            count: 0,
            full: digits_per_word(base),
        }
    }

    /// Adds a digit, and the group to `value` once it is full.
    fn push(&mut self, digit: u32, value: &mut Vec<u64>) {
        self.digits = self.digits.wrapping_mul(u64::from(self.base)) + u64::from(digit);
        self.count += 1;
        if self.count == self.full {
            self.flush(value);
        }
    }

    /// Adds the digits collected so far to `value`.
    fn flush(&mut self, value: &mut Vec<u64>) {
        if self.count == 0 {
            return;
        }
        if value.is_empty() {
            value.push(self.digits);
        } else {
            let scale = u64::from(self.base).wrapping_pow(self.count);
            // A full group of base 2 or 16 scales by a whole word.
            if scale == 0 {
                value.insert(0, self.digits);
            } else {
                mul_add_word(value, scale, self.digits);
            }
        }
        (self.digits, self.count) = (0, 0);
    }
}

/// The base that the start of `text` chooses, and whether a prefix
/// chose it. A prefix is taken off `text`. A zero that makes an
/// integer octal stays, and is read as its first digit.
fn start(text: &mut &[u8], fraction: bool) -> (u32, bool) {
    let &[b'0', ref rest @ ..] = *text else {
        return (10, false);
    };
    let base = match rest.first() {
        Some(b'b' | b'B') => 2,
        Some(b'o' | b'O') => 8,
        Some(b'x' | b'X') => 16,
        Some(_) if !fraction => return (8, false),
        _ => return (10, false),
    };
    *text = rest.get(1..).unwrap_or_default();
    (base, true)
}

/// The value of `byte` as a digit, in any base up to 16.
fn digit(byte: u8) -> Option<u32> {
    char::from(byte).to_digit(16)
}

/// Reads the longest number at the start of `text` and takes it off
/// `text`: Go's `nat.scan` with base 0, where a prefix chooses the
/// base and `_` may separate digits. With `fraction` the number may
/// have a point, and a leading `0` alone is no octal prefix.
///
/// The result is `None` for what Go reports as an error: no digits, or
/// a separator that does not separate two digits.
pub fn scan(text: &mut &[u8], mut fraction: bool) -> Option<Scanned> {
    let (base, prefixed) = start(text, fraction);
    // A separator may follow a prefix as it may follow a digit.
    let mut before = if prefixed {
        Before::Digit
    } else {
        Before::Other
    };
    let mut count = 0;
    let mut point = None;
    let mut misplaced = false;
    let mut value = Vec::new();
    let mut group = Group::new(base);
    while let Some((&byte, rest)) = text.split_first() {
        if byte == b'.' && fraction {
            fraction = false;
            misplaced |= before == Before::Separator;
            before = Before::Other;
            point = Some(count);
        } else if byte == b'_' {
            misplaced |= before != Before::Digit;
            before = Before::Separator;
        } else {
            let Some(digit) = digit(byte).filter(|&digit| digit < base) else {
                break;
            };
            before = Before::Digit;
            count += 1;
            group.push(digit, &mut value);
        }
        *text = rest;
    }
    if misplaced || before == Before::Separator {
        return None;
    }
    if count == 0 {
        return None;
    }
    group.flush(&mut value);
    Some(Scanned {
        value: trim(value),
        base,
        fraction: point.map_or(0, |point| count - point),
    })
}

/// Ten to the power of the digits that fit in a word.
const DECIMAL_GROUP: u64 = 10_000_000_000_000_000_000;

/// Writes `x` in decimal.
///
/// # Errors
///
/// When `out` refuses the text.
pub fn write_decimal<W: fmt::Write>(x: &[u64], out: &mut W) -> fmt::Result {
    if let [word] = *x {
        return write!(out, "{word}");
    }
    let divisor = Divisor::new(DECIMAL_GROUP);
    let mut rest = x.to_vec();
    let mut groups = Vec::with_capacity(x.len() + x.len() / 16 + 1);
    while !rest.is_empty() {
        groups.push(divisor.divide_all(&mut rest));
        rest = trim(rest);
    }
    let mut groups = groups.iter().rev();
    let top = groups.next().copied().unwrap_or_default();
    write!(out, "{top}")?;
    groups.try_for_each(|group| write!(out, "{group:019}"))
}
