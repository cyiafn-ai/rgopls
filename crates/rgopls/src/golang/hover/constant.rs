//! The hover of an expression that is no name and has a value: gopls's
//! `hoverConstantExpr`, the value, or the character a literal or one of
//! its escape sequences stands for, with its code point and name.

use goconstant::{Kind, Value, int64_val, make_from_literal};
use gosyntax::ast::{BasicLit, Expr, ExprId, Node, Pos};
use gosyntax::literal::{unquote_bytes, unquote_first};
use gosyntax::token::Token;
use gounicode::{decode_first, is_print, name};

use super::{File, Hover, Told, Unbuilt};

/// What a constant shows: its value in words, the character it stands
/// for, and the part of the file both are about.
struct Shown {
    value: String,
    ch: Option<char>,
    start: Pos,
    end: Pos,
}

/// The error of Go's `strconv` for a text that is no literal.
const SYNTAX: &str = "invalid syntax";

/// What a whole number written as `text`, to another base than ten,
/// shows: its value in decimal and, for a hexadecimal one, the character
/// whose code point it is, if there is one.
fn based(text: &[u8], (start, end): (Pos, Pos)) -> Option<Shown> {
    let value = make_from_literal(text, Token::Int).ok()?;
    if value.kind() != Kind::Int {
        return None;
    }
    let hex = matches!(text.get(..2), Some(b"0x" | b"0X"));
    if !hex && !matches!(text.get(..2), Some(b"0o" | b"0O" | b"0b" | b"0B")) {
        return None;
    }
    let ch = int64_val(&value)
        .ok()
        .and_then(|(code, exact)| {
            let code = u32::try_from(code).ok().filter(|_| exact && hex)?;
            char::from_u32(code)
        })
        .and_then(described);
    Some(Shown {
        value: value.exact_string(),
        ch,
        start,
        end,
    })
}

/// The character a hover describes: any but NUL, which gopls's zero rune
/// stands for "no character".
fn described(ch: char) -> Option<char> {
    Some(ch).filter(|&ch| ch != '\0')
}

/// What the rune literal `text` shows: its character.
///
/// # Errors
///
/// gopls's, for a literal that is no character of UTF-8.
fn rune(text: &[u8], (start, end): (Pos, Pos)) -> Result<Option<Shown>, Hover> {
    let Ok(value) = unquote_bytes(text) else {
        return Ok(None);
    };
    match decode_first(&value) {
        Some((char::REPLACEMENT_CHARACTER, _)) | None => Err(Hover::Failed("rune error".into())),
        Some((ch, _)) => Ok(Some(Shown {
            value: String::new(),
            ch: described(ch),
            start,
            end,
        })),
    }
}

/// x/tools' `walkStringLiteral`: the place in the string literal `lit`
/// and the offset in its value where a walk over its characters stops,
/// before the one that passes `target` or `offset`.
fn walk(file: &File, lit: BasicLit, (target, offset): (Pos, usize)) -> (Pos, usize) {
    let raw = lit.value(file.src());
    let spelled = lit.end.offset() - lit.pos.offset();
    let normalised = spelled > raw.len();
    let quote = raw.first().copied().unwrap_or(b'"');
    let mut rest = raw.get(1..raw.len().saturating_sub(1)).unwrap_or_default();
    let (mut at, mut pos) = (0, lit.pos.plus(1));
    while !rest.is_empty() {
        // Go reads a character it cannot read as the empty value with
        // nothing after it.
        let (code, size) = unquote_first(rest, quote).unwrap_or((0, rest.len()));
        let mut next = pos.plus(u32::try_from(size).unwrap_or(u32::MAX));
        if normalised && code == u32::from('\n') {
            next = next.plus(1);
        }
        let len = char::from_u32(code).map_or(3, char::len_utf8);
        if next > target || at + len > offset {
            break;
        }
        rest = rest.get(size..).unwrap_or_default();
        (at, pos) = (at + len, next);
    }
    (pos, at)
}

/// What the string literal `lit` shows at `start`: the character of
/// the escape sequence there, if there is one.
///
/// # Errors
///
/// gopls's, where Go cannot read the literal or the sequence.
fn escaped(file: &File, lit: BasicLit, start: Pos) -> Result<Option<Shown>, Hover> {
    let failed = || Hover::Failed(SYNTAX.into());
    let raw = lit.value(file.src());
    let quote = raw.first().copied().unwrap_or(b'"');
    let value = unquote_bytes(&raw).map_err(|_syntax| failed())?;
    // gopls walks a second time to the offset the first walk found,
    // which ends at the same place.
    let (pos, _) = walk(file, lit, (start, value.len()));
    let rest = file
        .src()
        .get(pos.offset()..lit.end.offset())
        .unwrap_or_default();
    if !rest.starts_with(b"\\") {
        return Ok(None);
    }
    let (code, size) = unquote_first(rest, quote).map_err(|_syntax| failed())?;
    let end = pos.plus(u32::try_from(size).unwrap_or(u32::MAX));
    Ok(char::from_u32(code).map(|ch| Shown {
        value: String::new(),
        ch: described(ch),
        start: pos,
        end,
    }))
}

/// What the literal `lit` with the value `value` shows at `start`.
fn literal(file: &File, lit: BasicLit, value: &Value, start: Pos) -> Result<Option<Shown>, Hover> {
    let text = lit.value(file.src());
    let span = (lit.pos, lit.end);
    match (value.kind(), lit.kind) {
        (Kind::Int, Token::Char) => rune(&text, span),
        (Kind::Int, Token::Int) => Ok(based(&text, span)),
        (Kind::String, _) => escaped(file, lit, start),
        _ => Ok(None),
    }
}

/// The text gopls shows for `shown`: the value, then the character as
/// itself where Go prints it, its code point and its name, without the
/// angle brackets that a name shared by many characters has.
fn text(shown: &Shown) -> String {
    let mut text = shown.value.clone();
    if let Some(ch) = shown.ch {
        let named = name(ch);
        let named = named
            .strip_prefix('<')
            .map_or(named, |inner| inner.trim_end_matches('>'));
        if !text.is_empty() {
            text.push_str(", ");
        }
        if is_print(ch) {
            text.push('\'');
            text.push(ch);
            text.push_str("', ");
        }
        let code = format!("U+{:04X}, ", u32::from(ch));
        text.push_str(&code);
        text.push_str(named);
    }
    text
}

/// The hover of the expression `x` of `file`, which is no name and has
/// the value `value`, for a selection that starts at `start`.
pub fn told(file: &File, x: ExprId, value: &Value, start: Pos) -> Hover {
    let tree = file.tree();
    let shown = if let Expr::BasicLit(lit) = x.kind() {
        match literal(file, tree.get(lit), value, start) {
            Ok(shown) => shown,
            Err(failed) => return failed,
        }
    } else {
        let node = Node::Expr(x);
        Some(Shown {
            value: value.to_string(),
            ch: None,
            start: tree.pos(node),
            end: tree.end(node),
        })
    };
    let Some(shown) = shown.filter(|shown| !shown.value.is_empty() || shown.ch.is_some()) else {
        return Hover::Nothing;
    };
    let Some(range) = file.range(shown.start, shown.end) else {
        return Hover::Unbuilt(Unbuilt::Unplaced);
    };
    let text = text(&shown);
    let told = Told {
        synopsis: text.clone(),
        documentation: text,
        ..Told::default()
    };
    Hover::Told(range, Box::new(told))
}
