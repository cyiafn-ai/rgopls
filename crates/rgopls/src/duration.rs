//! Lengths of time as Go's `time` package reads and prints them:
//! `time.ParseDuration` and `Duration.String`.

/// The nanoseconds in a second.
const SECOND: u64 = 1_000_000_000;

/// The largest count Go lets a part of a duration reach: one more than
/// the largest duration, because a negative one may be that long.
const LIMIT: u64 = 1 << 63;

/// Why Go's `time.ParseDuration` refuses a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal<'a> {
    /// It is no duration, or one too long to hold.
    Invalid,
    /// A number has no unit after it.
    NoUnit,
    /// What comes after a number is none of the units.
    Unit(&'a str),
}

impl Refusal<'_> {
    /// The error of `time.ParseDuration` for `text`, which it refused
    /// for this reason.
    #[must_use]
    pub fn message(self, text: &str) -> String {
        let text = quote(text);
        match self {
            Self::Invalid => format!("time: invalid duration {text}"),
            Self::NoUnit => format!("time: missing unit in duration {text}"),
            Self::Unit(unit) => format!("time: unknown unit {} in duration {text}", quote(unit)),
        }
    }
}

/// `text` between quotes as Go's `time` package shows it in an error:
/// a quote and a backslash behind a backslash, and each byte of a
/// control character or of one outside ASCII as `\x` and two digits.
fn quote(text: &str) -> String {
    let mut quoted = String::from("\"");
    for ch in text.chars() {
        if ch.is_ascii() && ch >= ' ' {
            quoted.push_str(if ch == '"' || ch == '\\' { "\\" } else { "" });
            quoted.push(ch);
            continue;
        }
        let digit = |nibble: u8| char::from_digit(u32::from(nibble), 16).unwrap_or('0');
        for byte in ch.encode_utf8(&mut [0; 4]).bytes() {
            quoted.extend(['\\', 'x', digit(byte >> 4), digit(byte & 0xf)]);
        }
    }
    quoted.push('"');
    quoted
}

/// The nanoseconds that `text` stands for as Go's `time.ParseDuration`
/// reads it. A duration is a sign and then numbers with units, such as
/// `1h2m3.5s`, or `0` alone.
///
/// # Errors
///
/// Why Go refuses the text.
pub fn parse(text: &str) -> Result<i64, Refusal<'_>> {
    let unsigned = text.strip_prefix('-');
    let negative = unsigned.is_some();
    let mut rest = unsigned.unwrap_or_else(|| text.strip_prefix('+').unwrap_or(text));
    if rest == "0" {
        return Ok(0);
    }
    if rest.is_empty() {
        return Err(Refusal::Invalid);
    }
    let mut total = 0_u64;
    while !rest.is_empty() {
        let (nanos, after) = term(rest)?;
        // Go adds without a check for wrapping, so two terms of 2^63
        // nanoseconds are the duration zero.
        total = total.wrapping_add(nanos);
        if total > LIMIT {
            return Err(Refusal::Invalid);
        }
        rest = after;
    }
    if negative {
        return Ok(0_i64.wrapping_sub_unsigned(total));
    }
    i64::try_from(total).or(Err(Refusal::Invalid))
}

/// The nanoseconds of the first number and unit of `text`, and the text
/// after them. Go looks at the number before the unit, so a number that
/// is too long is the error also when the unit is none.
fn term(text: &str) -> Result<(u64, &str), Refusal<'_>> {
    let (whole, rest) = digits(text);
    let (fraction, rest) = rest.strip_prefix('.').map_or(("", rest), digits);
    let whole_digits = whole;
    let whole = leading_int(whole).ok_or(Refusal::Invalid)?;
    if whole_digits.is_empty() && fraction.is_empty() {
        return Err(Refusal::Invalid);
    }
    let end = rest.find(|ch: char| ch == '.' || ch.is_ascii_digit());
    let (unit, rest) = rest.split_at(end.unwrap_or(rest.len()));
    let per: u64 = match unit {
        "ns" => 1,
        "us" | "\u{b5}s" | "\u{3bc}s" => 1_000,
        "ms" => 1_000_000,
        "s" => SECOND,
        "m" => 60 * SECOND,
        "h" => 3_600 * SECOND,
        "" => return Err(Refusal::NoUnit),
        _ => return Err(Refusal::Unit(unit)),
    };
    if whole > LIMIT / per {
        return Err(Refusal::Invalid);
    }
    let nanos = whole * per + part(fraction, per);
    if nanos > LIMIT {
        return Err(Refusal::Invalid);
    }
    Ok((nanos, rest))
}

/// The digits `text` starts with, and the text after them.
fn digits(text: &str) -> (&str, &str) {
    let end = text.find(|ch: char| !ch.is_ascii_digit());
    text.split_at(end.unwrap_or(text.len()))
}

/// The number that `digits` write, or nothing if it is above 2^63.
fn leading_int(digits: &str) -> Option<u64> {
    digits.bytes().try_fold(0_u64, |number, digit| {
        let number = number.checked_mul(10)?;
        let number = number.checked_add(u64::from(digit - b'0'))?;
        (number <= LIMIT).then_some(number)
    })
}

/// The nanoseconds of the fraction `digits` of a unit. Go computes this
/// in floating point and drops what is less than a nanosecond, and it
/// stops reading digits once they no longer fit 63 bits.
fn part(digits: &str, unit: u64) -> u64 {
    let (mut number, mut scale) = (0_u64, 1.0_f64);
    for digit in digits.bytes() {
        let next = number.checked_mul(10);
        let next = next.and_then(|next| next.checked_add(u64::from(digit - b'0')));
        let Some(next) = next.filter(|&next| next <= LIMIT) else {
            break;
        };
        number = next;
        scale *= 10.0;
    }
    truncate(float(number) * (float(unit) / scale))
}

/// `number` as the nearest floating-point number.
fn float(number: u64) -> f64 {
    let high = u32::try_from(number >> 32).unwrap_or(u32::MAX);
    let low = u32::try_from(number & 0xffff_ffff).unwrap_or(u32::MAX);
    f64::from(high).mul_add(4_294_967_296.0, f64::from(low))
}

/// The whole part of `number`, which is not negative and below 2^52: a
/// fraction of an hour is less than 2^42 nanoseconds.
const fn truncate(number: f64) -> u64 {
    let bits = number.to_bits();
    let exponent = (bits >> 52) & 0x7ff;
    let digits = (bits & ((1 << 52) - 1)) | (1 << 52);
    match exponent {
        ..1023 => 0,
        _ => digits >> 1075_u64.saturating_sub(exponent),
    }
}

/// `nanos` nanoseconds as Go's `Duration.String` prints them: `1m30s`,
/// `1.5ms`, `0s`.
pub fn format(nanos: i64) -> String {
    let total = nanos.unsigned_abs();
    let sign = if nanos < 0 { "-" } else { "" };
    let (unit, per) = match total {
        0 => return "0s".into(),
        1..1_000 => ("ns", 1),
        1_000..1_000_000 => ("\u{b5}s", 1_000),
        1_000_000..SECOND => ("ms", 1_000_000),
        _ => ("s", SECOND),
    };
    let (count, rest) = (total / per, fraction(total % per, per));
    if per < SECOND {
        return format!("{sign}{count}{rest}{unit}");
    }
    let (minutes, hours) = (count / 60, count / 3_600);
    let hours = if hours > 0 {
        format!("{hours}h")
    } else {
        String::new()
    };
    let minutes = if minutes > 0 {
        format!("{}m", minutes % 60)
    } else {
        String::new()
    };
    format!("{sign}{hours}{minutes}{}{rest}s", count % 60)
}

/// The fraction `part / whole` as a point and digits without zeros at
/// the end, or nothing for zero. `whole` is a power of ten.
fn fraction(part: u64, whole: u64) -> String {
    if part == 0 {
        return String::new();
    }
    let width = usize::try_from(whole.ilog10()).unwrap_or_default();
    let digits = format!("{part:0width$}");
    format!(".{}", digits.trim_end_matches('0'))
}
