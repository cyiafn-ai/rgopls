//! Floats as text: `strconv.FormatFloat` with the format `g`, which is
//! what `%v` and `%g` of Go's `fmt` print.

/// `value` as `strconv.FormatFloat(value, 'g', digits, 64)` writes it,
/// and with no `digits` as it writes the shortest text that reads back
/// to `value`, which is `digits` of -1 in Go.
///
/// The text has an exponent, of two digits at least, when the exponent
/// is below -4 or not below `digits`, or six for the shortest text.
#[must_use]
pub fn format_float(value: f64, digits: Option<usize>) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-Inf" } else { "+Inf" }.to_owned();
    }
    let wanted = digits.map(|digits| digits.max(1));
    let text = wanted.map_or_else(|| shortest(value), |digits| rounded(value, digits));
    let (mantissa, power) = text.split_once('e').unwrap_or((&text, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    let sign = if mantissa.starts_with('-') { "-" } else { "" };
    let all: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let significant = all.trim_end_matches('0');
    if significant.is_empty() {
        return format!("{sign}0");
    }
    let limit = i32::try_from(wanted.unwrap_or(6)).unwrap_or(i32::MAX);
    let places = usize::try_from(power.unsigned_abs()).unwrap_or(usize::MAX);
    if power < -4 || power >= limit {
        let (first, rest) = significant.split_at_checked(1).unwrap_or((significant, ""));
        let point = if rest.is_empty() { "" } else { "." };
        let direction = if power < 0 { '-' } else { '+' };
        format!("{sign}{first}{point}{rest}e{direction}{places:02}")
    } else if power < 0 {
        format!("{sign}0.{}{significant}", "0".repeat(places - 1))
    } else {
        let whole = format!("{significant:0<width$}", width = places + 1);
        let (whole, part) = whole.split_at_checked(places + 1).unwrap_or((&whole, ""));
        let point = if part.is_empty() { "" } else { "." };
        format!("{sign}{whole}{point}{part}")
    }
}

/// `value` in `digits` digits and an exponent, correctly rounded: an
/// exact half goes to the even digit, in Rust as in Go.
fn rounded(value: f64, digits: usize) -> String {
    format!("{value:.*e}", digits.saturating_sub(1))
}

/// `value` in the fewest digits that read back to it, and an exponent.
///
/// Where two such texts are as near to `value`, an exact half, Rust
/// prints the upper one and Go the one that ends in an even digit,
/// which is what rounding to that many digits gives.
fn shortest(value: f64) -> String {
    let text = format!("{value:e}");
    let mantissa = text.split('e').next().unwrap_or_default();
    let digits = mantissa.bytes().filter(u8::is_ascii_digit).count();
    let even = rounded(value, digits);
    if even.parse() == Ok(value) {
        even
    } else {
        text
    }
}
