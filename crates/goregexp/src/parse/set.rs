//! Classes: bracketed ones such as `[^a-z[:digit:]\s]`, and the escapes
//! that name one, such as `\d`.

use super::cursor::Cursor;
use crate::class::{self, Class};
use crate::fault::{Code, SyntaxError};

/// Reads a bracketed class, from its `[` to its `]`. `fold` says whether
/// letters match either case.
pub fn bracketed(cursor: &mut Cursor<'_>, fold: bool) -> Result<Class, SyntaxError> {
    let start = cursor.pos;
    cursor.pos += 1;
    let negated = cursor.eat(b'^');
    let mut class = Class::default();
    // A `]` that comes first is a member, not the end.
    let mut first = true;
    while first || cursor.peek() != Some(b']') {
        first = false;
        if !posix(cursor, &mut class, fold)? && !escaped(cursor, &mut class, fold)? {
            range(cursor, &mut class, fold, start)?;
        }
    }
    cursor.pos += 1;
    class.clean();
    if negated {
        class.negate();
    }
    Ok(class)
}

/// Reads a POSIX class such as `[:alpha:]` into `class` if one is next,
/// and reports whether one was.
fn posix(cursor: &mut Cursor<'_>, class: &mut Class, fold: bool) -> Result<bool, SyntaxError> {
    let Some(after) = cursor.rest().strip_prefix("[:") else {
        return Ok(false);
    };
    let Some(length) = after.find(":]") else {
        return Ok(false);
    };
    let start = cursor.pos;
    cursor.pos += length + 4;
    let name = after.get(..length).unwrap_or_default();
    let Some(group) = class::posix(name) else {
        return Err(cursor.fail(Code::InvalidCharRange, start));
    };
    class.push_group(group, fold);
    Ok(true)
}

/// Reads `\d`, `\D`, `\s`, `\S`, `\w` or `\W` into `class` if one is next,
/// and reports whether one was. `\p` and `\P` are an error: see
/// [`Code::UnsupportedUnicodeClass`].
pub fn escaped(
    cursor: &mut Cursor<'_>,
    class: &mut Class,
    fold: bool,
) -> Result<bool, SyntaxError> {
    let rest = cursor.rest();
    let Some(&letter) = rest
        .strip_prefix('\\')
        .and_then(|name| name.as_bytes().first())
    else {
        return Ok(false);
    };
    if matches!(letter, b'p' | b'P') {
        return Err(unicode_class(rest));
    }
    let Some(group) = class::perl(letter) else {
        return Ok(false);
    };
    cursor.pos += 2;
    class.push_group(group, fold);
    Ok(true)
}

/// The error for the `\pN` or `\p{Name}` at the start of `rest`.
fn unicode_class(rest: &str) -> SyntaxError {
    let name = rest.get(2..).unwrap_or_default();
    let end = if name.starts_with('{') {
        rest.find('}').map_or(rest.len(), |close| close + 1)
    } else {
        2 + name.chars().next().map_or(0, char::len_utf8)
    };
    let expr = rest.get(..end).unwrap_or_default();
    SyntaxError::new(Code::UnsupportedUnicodeClass, expr)
}

/// Reads one character or a range such as `a-z` into `class`. `set` is
/// where the bracketed class began.
fn range(
    cursor: &mut Cursor<'_>,
    class: &mut Class,
    fold: bool,
    set: usize,
) -> Result<(), SyntaxError> {
    let start = cursor.pos;
    let low = member(cursor, set)?;
    let mut high = low;
    // `[a-]` is an `a` and a `-`, so a range needs more than the `]`.
    let rest = cursor.rest().as_bytes();
    if rest.len() >= 2 && rest.first() == Some(&b'-') && rest.get(1) != Some(&b']') {
        cursor.pos += 1;
        high = member(cursor, set)?;
        if high < low {
            return Err(cursor.fail(Code::InvalidCharRange, start));
        }
    }
    if fold {
        class.push_folded(low, high);
    } else {
        class.push(low, high);
    }
    Ok(())
}

/// Reads one member of a bracketed class that began at `set`.
fn member(cursor: &mut Cursor<'_>, set: usize) -> Result<u32, SyntaxError> {
    if cursor.peek() == Some(b'\\') {
        return cursor.escape();
    }
    let Some(ch) = cursor.bump() else {
        return Err(cursor.fail(Code::MissingBracket, set));
    };
    Ok(u32::from(ch))
}
