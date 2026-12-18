//! The kinds an argument of a printf-like call should have by its
//! verb: gopls's `printf.go`.

use goconstant::Kind;
use gosyntax::ast::{CallExpr, Id};
use gotypes::{Basic, identical};

use super::Completer;
use super::place::{named_by, object_of, tv, var_types};
use super::types::{Kinds, signature_of};

/// The kinds the argument `at` of the call `id` should have, where
/// the function ends in `f` and takes a constant format before its
/// variadic arguments: gopls's `printfArgKind`.
pub(super) fn printf_arg_kind(c: &Completer<'_>, id: Id<CallExpr>, at: usize) -> Kinds {
    let tree = c.tree();
    let call = tree.get(id);
    let Some(name) = named_by(tree, call.fun) else {
        return Kinds::default();
    };
    let Some(obj) = object_of(c, name) else {
        return Kinds::default();
    };
    if !gotypes::name(c.store, obj).ends_with('f') {
        return Kinds::default();
    }
    let typ = c.store.objects.get(obj).and_then(|object| object.typ);
    let Some(sig) = typ.and_then(|typ| signature_of(c.store, typ)) else {
        return Kinds::default();
    };
    let params = var_types(c, sig.params);
    let count = params.len();
    if !sig.variadic || count < 2 || at + 1 < count {
        return Kinds::default();
    }
    let format_type = params.get(count - 2).copied().flatten();
    if !format_type.is_some_and(|typ| identical(c.store, typ, Basic::String.id())) {
        return Kinds::default();
    }
    let arg = tree.list(call.args).get(count - 2).copied();
    let value = arg.and_then(|arg| tv(c, arg)).and_then(|tv| tv.value);
    let Some(value) = value.filter(|value| value.kind() == Kind::String) else {
        return Kinds::default();
    };
    let Ok(format) = goconstant::string_val(value) else {
        return Kinds::default();
    };
    let operand = i64::try_from(at + 2 - count).unwrap_or(i64::MAX);
    operand_kind(&format, operand)
}

/// The kinds the operand `operand` of the format `format` should have,
/// counted from 1: gopls's `formatOperandKind`.
fn operand_kind(mut format: &[u8], operand: i64) -> Kinds {
    let mut prev = 0;
    let mut kind = Kinds::default();
    while let Some(at) = format.iter().position(|&b| b == b'%') {
        let (rest, verbs) = parse_verb(format.get(at + 1..).unwrap_or_default(), prev);
        format = rest;
        for (idx, verb) in verbs {
            if idx == operand {
                kind = merged(kind, verb);
            }
            prev = idx;
        }
    }
    kind
}

/// The kinds `kind` of an operand that the verb wanting `verb` also
/// formats.
const fn merged(kind: Kinds, verb: Kinds) -> Kinds {
    if kind.is_empty() {
        verb
    } else if verb.is_empty() {
        kind
    } else {
        kind.both(verb)
    }
}

/// The rest of a format after a verb, and the operands of the verb
/// with the kinds they should have.
type Verbs<'f> = (&'f [u8], Vec<(i64, Kinds)>);

/// The first character of `bytes` and its length, the error character
/// of length 1 where they start with no character: Go's
/// `utf8.DecodeRuneInString`.
fn first_char(bytes: &[u8]) -> (char, usize) {
    (1..=4.min(bytes.len()))
        .find_map(|len| {
            let ch = std::str::from_utf8(bytes.get(..len)?)
                .ok()?
                .chars()
                .next()?;
            Some((ch, len))
        })
        .unwrap_or((char::REPLACEMENT_CHARACTER, 1))
}

/// The operands of the verb that starts `format` after its `%`, with
/// the rest of the format: gopls's `parsePrintfVerb`. An operand is
/// counted from 1, and an index in brackets can make it any `int`.
fn parse_verb(mut format: &[u8], mut prev: i64) -> Verbs<'_> {
    let mut verbs = Vec::new();
    while !format.is_empty() {
        let (ch, len) = first_char(format);
        format = format.get(len..).unwrap_or_default();
        let kind = match ch {
            '%' => return (format, Vec::new()),
            '*' => {
                prev += 1;
                verbs.push((prev, Kinds::INT));
                continue;
            }
            '[' => {
                let Some(close) = format.iter().position(|&b| b == b']') else {
                    return (format, Vec::new());
                };
                let number = std::str::from_utf8(format.get(..close).unwrap_or_default())
                    .ok()
                    .and_then(go_atoi);
                format = format.get(close + 1..).unwrap_or_default();
                let Some(number) = number else {
                    return (format, Vec::new());
                };
                prev = number.wrapping_sub(1);
                continue;
            }
            't' => Kinds::BOOL,
            'c' | 'd' | 'o' | 'O' | 'U' => Kinds::INT,
            'e' | 'E' | 'f' | 'F' | 'g' | 'G' => Kinds::FLOAT.and(Kinds::COMPLEX),
            'b' => Kinds::INT
                .and(Kinds::FLOAT)
                .and(Kinds::COMPLEX)
                .and(Kinds::BYTES),
            'q' | 's' => Kinds::STRING
                .and(Kinds::BYTES)
                .and(Kinds::STRINGER)
                .and(Kinds::ERROR),
            'x' | 'X' => Kinds::STRING
                .and(Kinds::BYTES)
                .and(Kinds::INT)
                .and(Kinds::FLOAT)
                .and(Kinds::COMPLEX),
            'p' => Kinds::PTR
                .and(Kinds::SLICE)
                .and(Kinds::MAP)
                .and(Kinds::FUNC)
                .and(Kinds::INTERFACE),
            'w' => Kinds::ERROR,
            '+' | '-' | '#' | ' ' | '.' | '0'..='9' => continue,
            _ => Kinds::default(),
        };
        prev += 1;
        verbs.push((prev, kind));
        break;
    }
    (format, verbs)
}

/// The number `text` as Go's `strconv.Atoi` reads it, within an `int`.
fn go_atoi(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}
