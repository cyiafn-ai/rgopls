//! The grammar of a note comment: Go's `parseComment` and the functions
//! under it.

use std::str;

use goregexp::Regex;
use gosyntax::literal::unquote;

use crate::fault::ParseError;
use crate::note::{Arg, Named, Note};
use crate::tokens::{Kind, Tokens};

/// The arguments of one note.
#[derive(Default)]
struct Arguments {
    args: Vec<Arg>,
    named: Vec<Named>,
}

/// Adds the notes of the comment text `text` to `notes`. `base` is the
/// offset in the file that Go counts the notes of this comment from.
pub fn parse(base: usize, text: &[u8], notes: &mut Vec<Note>) -> Result<(), ParseError> {
    let mut tokens = Tokens::new(text);
    let mut found = Vec::new();
    comment(&mut tokens, base, &mut found);
    let offset = Some(base + tokens.peek().start);
    tokens.into_fault().map_or_else(
        || {
            notes.append(&mut found);
            Ok(())
        },
        |message| {
            Err(ParseError {
                offset,
                message: message.into(),
            })
        },
    )
}

/// A list of notes separated by commas or line ends.
fn comment(tokens: &mut Tokens<'_>, base: usize, notes: &mut Vec<Note>) {
    loop {
        tokens.skip_newlines();
        let kind = tokens.kind();
        if kind == Kind::Eof {
            return;
        }
        if kind != Kind::Ident {
            unexpected(tokens, "parsing comment, expect identifier");
            return;
        }
        notes.extend(note(tokens, base));
        let kind = tokens.kind();
        if kind == Kind::Eof {
            return;
        }
        if !matches!(kind, Kind::Comma | Kind::Newline) {
            unexpected(tokens, "parsing comment, expect separator");
            return;
        }
        tokens.take();
    }
}

/// Records that the next token is not allowed in `context`.
fn unexpected(tokens: &mut Tokens<'_>, context: &str) {
    let found = tokens.describe();
    tokens.fail(format!("unexpected {found} {context}"));
}

/// One note: a name, then an argument list if a `(` follows.
fn note(tokens: &mut Tokens<'_>, base: usize) -> Option<Note> {
    let pos = base + tokens.peek().start;
    let name = text_of(tokens.take());
    let kind = tokens.kind();
    let arguments = if matches!(kind, Kind::Comma | Kind::Newline | Kind::Eof) {
        None
    } else if kind == Kind::Open {
        Some(argument_list(tokens)?)
    } else {
        unexpected(tokens, "parsing note");
        return None;
    };
    let (args, named) = match arguments {
        Some(Arguments { args, named }) => (Some(args), named),
        None => (None, Vec::new()),
    };
    Some(Note {
        pos,
        name,
        args,
        named,
    })
}

/// A token's bytes as text. Names and literals are UTF-8, or the scanner
/// has recorded an error.
fn text_of(token: &[u8]) -> String {
    String::from_utf8_lossy(token).into_owned()
}

/// The arguments between `(` and `)`: positional ones, then named ones.
fn argument_list(tokens: &mut Tokens<'_>) -> Option<Arguments> {
    let mut list = Arguments::default();
    tokens.take();
    tokens.skip_newlines();
    while tokens.kind() != Kind::Close {
        let (name, value) = argument(tokens);
        add_argument(tokens, &mut list, name, value)?;
        if tokens.kind() != Kind::Comma {
            break;
        }
        tokens.take();
        tokens.skip_newlines();
    }
    if tokens.kind() != Kind::Close {
        unexpected(tokens, "parsing argument list");
        return None;
    }
    tokens.take();
    Some(list)
}

/// Adds one argument to `list`, unless its name repeats or it is a
/// positional argument after a named one.
fn add_argument(
    tokens: &mut Tokens<'_>,
    list: &mut Arguments,
    name: Option<String>,
    value: Arg,
) -> Option<()> {
    let Some(name) = name else {
        if !list.named.is_empty() {
            tokens.fail("positional argument follows named argument".to_owned());
            return None;
        }
        list.args.push(value);
        return Some(());
    };
    if list.named.iter().any(|named| named.name == name) {
        let quoted = gosyntax::literal::quote(&name);
        tokens.fail(format!("duplicate named argument {quoted}"));
        return None;
    }
    list.named.push(Named { name, value });
    Some(())
}

/// One argument and its name, if it is written `name=value`. After an
/// error the value is `nil`, and the caller sees the comment as ended.
fn argument(tokens: &mut Tokens<'_>) -> (Option<String>, Arg) {
    let mut name = None;
    loop {
        if tokens.kind() != Kind::Ident {
            return (name, literal(tokens));
        }
        let word = text_of(tokens.take());
        let value = match word.as_str() {
            "true" => Arg::Bool(true),
            "false" => Arg::Bool(false),
            "nil" => Arg::Nil,
            "re" => regex(tokens),
            _ if name.is_none() && tokens.kind() == Kind::Equals => {
                tokens.take();
                name = Some(word);
                continue;
            }
            _ => Arg::Ident(word),
        };
        return (name, value);
    }
}

/// The pattern after `re`: a string literal, compiled.
fn regex(tokens: &mut Tokens<'_>) -> Arg {
    if tokens.kind() != Kind::Str {
        let found = tokens.describe();
        tokens.fail(format!("re must be followed by string, got {found}"));
        return Arg::Nil;
    }
    let Some(pattern) = string(tokens) else {
        return Arg::Nil;
    };
    match Regex::new(&pattern) {
        Ok(regex) => Arg::Regex(Box::new(regex)),
        Err(error) => {
            tokens.fail(format!("invalid regular expression {pattern}: {error}"));
            Arg::Nil
        }
    }
}

/// The value of the string literal that is next.
fn string(tokens: &mut Tokens<'_>) -> Option<String> {
    let literal = tokens.take();
    let value = str::from_utf8(literal).ok().map(unquote);
    if let Some(Ok(value)) = value {
        return Some(value.into_owned());
    }
    let literal = text_of(literal);
    tokens.fail(format!("cannot read the string literal {literal}"));
    None
}

/// An argument that does not start with a name: a string, a number or a
/// negative number.
fn literal(tokens: &mut Tokens<'_>) -> Arg {
    let kind = tokens.kind();
    if kind == Kind::Str {
        return string(tokens).map_or(Arg::Nil, Arg::Str);
    }
    if matches!(kind, Kind::Int | Kind::Float) {
        return number(tokens, "");
    }
    if kind == Kind::Minus {
        tokens.take();
        if matches!(tokens.kind(), Kind::Int | Kind::Float) {
            return number(tokens, "-");
        }
        let found = tokens.describe();
        tokens.fail(format!(
            "unexpected '-' not followed by number, got {found}"
        ));
    } else if kind == Kind::Char {
        let literal = text_of(tokens.take());
        tokens.fail(format!("unexpected char literal {literal}"));
    } else {
        unexpected(tokens, "parsing argument");
    }
    Arg::Nil
}

/// The value of the number literal that is next, with `sign` before it.
fn number(tokens: &mut Tokens<'_>, sign: &str) -> Arg {
    let float = tokens.kind() == Kind::Float;
    let digits = text_of(tokens.take()).replace('_', "");
    let value = if float {
        format!("{sign}{digits}").parse().ok().map(Arg::Float)
    } else {
        integer(sign, &digits).map(Arg::Int)
    };
    value.unwrap_or_else(|| {
        let kind = if float { "float" } else { "int" };
        tokens.fail(format!("cannot convert {sign}{digits} to {kind}"));
        Arg::Nil
    })
}

/// The value of an integer literal without its underscores, as Go's
/// `strconv.ParseInt` with base 0 reads it: the prefix gives the base, and
/// a leading zero means octal.
fn integer(sign: &str, digits: &str) -> Option<i64> {
    let lower = digits.to_ascii_lowercase();
    let (radix, digits) = if let Some(hex) = lower.strip_prefix("0x") {
        (16, hex)
    } else if let Some(binary) = lower.strip_prefix("0b") {
        (2, binary)
    } else if let Some(octal) = lower.strip_prefix("0o") {
        (8, octal)
    } else if lower.len() > 1 && lower.starts_with('0') {
        (8, lower.get(1..)?)
    } else {
        (10, lower.as_str())
    };
    let magnitude = i128::from_str_radix(digits, radix).ok()?;
    let value = if sign.is_empty() {
        magnitude
    } else {
        -magnitude
    };
    i64::try_from(value).ok()
}
