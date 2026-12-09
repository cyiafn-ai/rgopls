//! Go's `time.Time.UnmarshalJSON`: whether the text of a JSON string
//! is a time, and Go's error when it is not.
//!
//! Go reads the string, with its escapes resolved, first with a strict
//! reader of RFC 3339 and, when that refuses it, with `time.Parse`
//! and the layout of RFC 3339, which takes all the strict reader does
//! and a little more: a comma before the fraction, an hour of one
//! digit, an offset of 24 hours. So the second reader alone decides,
//! and it alone is here. Only whether the text is a time is worked
//! out, and the error. The instant is not.

use std::fmt::Write as _;

/// The layout Go parses the text by.
const LAYOUT: &str = "2006-01-02T15:04:05Z07:00";

/// Whether `raw`, the bytes of a string, are a time to Go.
///
/// # Errors
///
/// The text of the error `time.Parse` returns.
pub fn check(raw: &[u8]) -> Result<(), String> {
    let mut reading = Reading {
        whole: raw,
        rest: raw,
    };
    reading.time()
}

/// How many days the month `month` of the year `year` has.
const fn days_in(month: u32, year: u32) -> u32 {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The number that `digits`, four at most, spell, if all of them are
/// digits.
fn spelt(digits: Option<&[u8]>) -> Option<u32> {
    let mut number = 0_u32;
    for &digit in digits? {
        if !digit.is_ascii_digit() {
            return None;
        }
        number = number * 10 + u32::from(digit - b'0');
    }
    Some(number)
}

/// `text` in quotes as Go's `time` package writes it in an error: a
/// byte that is no printable ASCII character as `\x` and its two
/// digits.
fn quote(text: &[u8]) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for &byte in text {
        if (b' '..0x80).contains(&byte) {
            if byte == b'"' || byte == b'\\' {
                out.push('\\');
            }
            out.push(char::from(byte));
        } else {
            // Writing to a string does not fail.
            let _written = write!(out, "\\x{byte:02x}");
        }
    }
    out.push('"');
    out
}

/// A text that `time.Parse` is reading by the layout of RFC 3339.
struct Reading<'a> {
    /// All of the text.
    whole: &'a [u8],
    /// What is not read yet.
    rest: &'a [u8],
}

impl<'a> Reading<'a> {
    /// The error for the part `part` of the layout, which `at`, the
    /// text from there on, does not spell.
    fn misspelt(&self, part: &str, at: &[u8]) -> String {
        format!(
            "parsing time {} as {}: cannot parse {} as {}",
            quote(self.whole),
            quote(LAYOUT.as_bytes()),
            quote(at),
            quote(part.as_bytes()),
        )
    }

    /// The error that says `what` of the whole text.
    fn said(&self, what: &str) -> String {
        format!("parsing time {}: {what}", quote(self.whole))
    }

    /// Reads the mark `mark` that stands between two numbers.
    fn mark(&mut self, mark: &str) -> Result<(), String> {
        match self.rest.strip_prefix(mark.as_bytes()) {
            Some(rest) => {
                self.rest = rest;
                Ok(())
            }
            None => Err(self.misspelt(mark, self.rest)),
        }
    }

    /// Reads a number of two digits, or of one if `fixed` is not set,
    /// for the part `part` of the layout: Go's `getnum`.
    fn number(&mut self, part: &str, fixed: bool) -> Result<u32, String> {
        let digit = |at: usize| {
            let byte = self.rest.get(at).filter(|byte| byte.is_ascii_digit());
            byte.map(|byte| u32::from(byte - b'0'))
        };
        let (number, len) = match (digit(0), digit(1)) {
            (Some(tens), Some(ones)) => (tens * 10 + ones, 2),
            (Some(ones), None) if !fixed => (ones, 1),
            _ => return Err(self.misspelt(part, self.rest)),
        };
        self.rest = self.rest.get(len..).unwrap_or_default();
        Ok(number)
    }

    /// Reads a number as `number` does, which must be below `limit`:
    /// `name` is what Go calls it when it is not.
    fn below(&mut self, part: &str, fixed: bool, limit: u32, name: &str) -> Result<u32, String> {
        let number = self.number(part, fixed)?;
        if number >= limit {
            return Err(self.said(&format!("{name} out of range")));
        }
        Ok(number)
    }

    /// Reads the year: four digits.
    fn year(&mut self) -> Result<u32, String> {
        let digits = self.rest.get(..4);
        let Some(year) = spelt(digits) else {
            return Err(self.misspelt("2006", self.rest));
        };
        self.rest = self.rest.get(4..).unwrap_or_default();
        Ok(year)
    }

    /// Reads past a fraction of the second, which Go takes after a
    /// period or a comma although the layout has none.
    fn fraction(&mut self) {
        if let [b'.' | b',', digit, ..] = self.rest
            && digit.is_ascii_digit()
        {
            let digits = self.rest.iter().skip(1);
            let len = 1 + digits.take_while(|byte| byte.is_ascii_digit()).count();
            self.rest = self.rest.get(len..).unwrap_or_default();
        }
    }

    /// Reads the zone: `Z`, or a sign with hours, a colon and minutes.
    fn zone(&mut self) -> Result<(), String> {
        const PART: &str = "Z07:00";
        let from: &'a [u8] = self.rest;
        if let Some(rest) = from.strip_prefix(b"Z") {
            self.rest = rest;
            return Ok(());
        }
        let Some((&[sign, _, _, b':', _, _], rest)) = from.split_first_chunk::<6>() else {
            return Err(self.misspelt(PART, from));
        };
        self.rest = rest;
        // Go reads the minutes only after hours of two digits, and
        // an offset of 24 hours or of 60 minutes is one to it.
        let two = |at: usize| spelt(from.get(at..at + 2));
        let hours = two(1);
        let minutes = hours.and_then(|_| two(4));
        if minutes.is_some_and(|minutes| minutes > 60) {
            return Err(self.said("time zone offset minute out of range"));
        }
        if hours.is_some_and(|hours| hours > 24) {
            return Err(self.said("time zone offset hour out of range"));
        }
        if minutes.is_none() || !matches!(sign, b'+' | b'-') {
            return Err(self.misspelt(PART, from));
        }
        Ok(())
    }

    /// Reads the whole text: Go's `time.Parse` with the layout of
    /// RFC 3339.
    fn time(&mut self) -> Result<(), String> {
        let year = self.year()?;
        self.mark("-")?;
        let month = self.number("01", true)?;
        if month == 0 || month > 12 {
            return Err(self.said("month out of range"));
        }
        self.mark("-")?;
        let day = self.number("02", true)?;
        self.mark("T")?;
        self.below("15", false, 24, "hour")?;
        self.mark(":")?;
        self.below("04", true, 60, "minute")?;
        self.mark(":")?;
        self.below("05", true, 60, "second")?;
        self.fraction();
        self.zone()?;
        if !self.rest.is_empty() {
            return Err(self.said(&format!("extra text: {}", quote(self.rest))));
        }
        if day == 0 || day > days_in(month, year) {
            return Err(self.said("day out of range"));
        }
        Ok(())
    }
}
