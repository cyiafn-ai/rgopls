//! The classes of ASCII bytes the scanner's inner loops test, as one lookup
//! table, so that a loop over plain text is a load and a mask per byte.
//!
//! Bytes of 0x80 and above, NUL and newline are in no class that lets a loop
//! run on: they need decoding, an error, or line bookkeeping.

/// Letters and the underscore: the bytes that can start an identifier.
pub const LETTER: u8 = 1 << 0;
/// Decimal digits.
pub const DECIMAL: u8 = 1 << 1;
/// Hexadecimal digits.
pub const HEX: u8 = 1 << 2;
/// Bytes a `//` comment runs over: all but NUL and newline.
pub const LINE_COMMENT: u8 = 1 << 3;
/// Bytes a `/* */` comment runs over: as [`LINE_COMMENT`], without `*`.
pub const BLOCK_COMMENT: u8 = 1 << 4;
/// Bytes an interpreted string runs over: as [`LINE_COMMENT`], without `"`
/// and `\`.
pub const STRING: u8 = 1 << 5;
/// Bytes a raw string runs over: as [`LINE_COMMENT`], without the backquote.
pub const RAW_STRING: u8 = 1 << 6;
/// Bytes an identifier runs over.
pub const IDENTIFIER: u8 = LETTER | DECIMAL;

/// The classes of every byte.
const CLASSES: [u8; 256] = {
    let mut classes = [0; 256];
    let mut rest = classes.as_mut_slice();
    let mut byte = 0_u8;
    while let Some((class, tail)) = rest.split_first_mut()
        && byte.is_ascii()
    {
        *class = classify(byte);
        byte += 1;
        rest = tail;
    }
    classes
};

/// The classes of one ASCII byte.
const fn classify(byte: u8) -> u8 {
    let mut classes = 0;
    if byte.is_ascii_alphabetic() || byte == b'_' {
        classes |= LETTER;
    }
    if byte.is_ascii_digit() {
        classes |= DECIMAL;
    }
    if byte.is_ascii_hexdigit() {
        classes |= HEX;
    }
    if byte != 0 && byte != b'\n' {
        classes |= LINE_COMMENT;
        if byte != b'*' {
            classes |= BLOCK_COMMENT;
        }
        if byte != b'"' && byte != b'\\' {
            classes |= STRING;
        }
        if byte != b'`' {
            classes |= RAW_STRING;
        }
    }
    classes
}

/// The classes of `byte`.
pub fn of(byte: u8) -> u8 {
    CLASSES.get(usize::from(byte)).copied().unwrap_or(0)
}

/// Whether `ch` is a character and in one of the classes of `mask`.
pub fn is(ch: Option<char>, mask: u8) -> bool {
    ch.and_then(|ch| u8::try_from(ch).ok())
        .is_some_and(|byte| of(byte) & mask != 0)
}
