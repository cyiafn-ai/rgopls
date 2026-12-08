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

/// Reads `\d`, `\D`, `\s`, `\S`, `\w`, `\W` or a Unicode class such as
/// `\pL` into `class` if one is next, and reports whether one was.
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
        cursor.pos += unicode(rest, class, fold)?;
        return Ok(true);
    }
    let Some(group) = class::perl(letter) else {
        return Ok(false);
    };
    cursor.pos += 2;
    class.push_group(group, fold);
    Ok(true)
}

/// Reads the Unicode class at the start of `rest` into `class`, such as
/// `\pL`, `\p{Greek}` or `\P{^Lu}`, and returns its length. A capital `P`
/// and a `^` before the name each stand for every character outside the
/// class.
fn unicode(rest: &str, class: &mut Class, fold: bool) -> Result<usize, SyntaxError> {
    let after = rest.get(2..).unwrap_or_default();
    let (name, len) = if after.starts_with('{') {
        let Some(close) = rest.find('}') else {
            return Err(SyntaxError::new(Code::InvalidCharRange, rest));
        };
        (rest.get(3..close).unwrap_or_default(), close + 1)
    } else {
        // Without braces the name is one character.
        let width = after.chars().next().map_or(0, char::len_utf8);
        (after.get(..width).unwrap_or_default(), 2 + width)
    };
    let capital = rest.as_bytes().get(1) == Some(&b'P');
    let (name, caret) = name
        .strip_prefix('^')
        .map_or((name, false), |name| (name, true));
    let Some(table) = gounicode::table(name) else {
        let expr = rest.get(..len).unwrap_or_default();
        return Err(SyntaxError::new(Code::InvalidCharRange, expr));
    };
    let fold = fold && table.folds();
    class.push_class(&Class::named(table, fold), capital != caret);
    Ok(len)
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
