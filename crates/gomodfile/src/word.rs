//! Tokens as values: Go's `parseString`, `parseVersion` and `AutoQuote`,
//! and the forms of a Go version and a toolchain name.

use gosyntax::literal::{quote_bytes, unquote_bytes};

use crate::modpath::{InvalidVersion, canonical_version};
use crate::replace::fix_version;
use crate::tree::{FileSyntax, Text};

/// Whether `path` is a directory, not a module path, as Go's
/// `modfile.IsDirectoryPath`: it starts with `.` or `..` as a path
/// element, or it is rooted, in the manner of Unix or of Windows.
#[must_use]
pub fn is_directory_path(path: &[u8]) -> bool {
    let dotted = [&b"."[..], b".."].iter().any(|dots| {
        let rest = path.strip_prefix(*dots);
        rest.is_some_and(|rest| matches!(rest.first(), None | Some(b'/' | b'\\')))
    });
    let drive = matches!(path, [letter, b':', ..] if letter.is_ascii_alphabetic());
    dotted || drive || matches!(path.first(), Some(b'/' | b'\\'))
}

/// Whether the token `text` is what nearly every token is: a bare word
/// that is its own value and needs no quotes. That is a token with no
/// quote, bracket or comma, because the lexer lets nothing else that
/// would need quotes into a token without quotes: no space, no character
/// that does not print, no start of a comment.
fn is_plain(text: &[u8]) -> bool {
    let special = |byte: &u8| {
        matches!(
            byte,
            b'"' | b'\'' | b'`' | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b','
        )
    };
    !text.iter().any(special)
}

/// Whether `text` must be quoted to be one token of a line, as Go's
/// `modfile.MustQuote`.
fn must_quote(text: &[u8]) -> bool {
    let odd = |ch: char| match ch {
        ' ' | '"' | '\'' | '`' => true,
        '(' | ')' | '[' | ']' | '{' | '}' | ',' => text.len() > 1,
        _ => !gounicode::is_print(ch),
    };
    let comment = |pair: &[u8]| pair == b"//" || pair == b"/*";
    let mut chars = text.utf8_chunks().flat_map(|chunk| chunk.valid().chars());
    text.is_empty() || text.windows(2).any(comment) || chars.any(odd)
}

/// Whether `text` is a Go version as the `go` directive wants it: Go's
/// `GoVersionRE`, `1.23`, `1.23.0` or `1.23rc1`.
pub fn is_go_version(text: &[u8]) -> bool {
    let after_minor = (!text.starts_with(b"0"))
        .then(|| number(text))
        .flatten()
        .and_then(|rest| rest.strip_prefix(b"."))
        .and_then(number);
    let Some(rest) = after_minor else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(b".").map_or(Some(rest), number) else {
        return false;
    };
    let letters = rest.iter().take_while(|byte| byte.is_ascii_lowercase());
    let letters = letters.count();
    let digits = rest.iter().skip(letters);
    let digits = digits.take_while(|byte| byte.is_ascii_digit()).count();
    rest.is_empty() || (letters > 0 && digits > 0 && letters + digits == rest.len())
}

/// Where the Go version is in a text that [`is_go_version`] refuses,
/// for the lax reading: Go's `laxGoVersionRE`. It is the two numbers
/// that a text like `1.21.0-rc1` or `v1.21x` starts with, where
/// something that is no digit follows them.
pub fn lax_go_version(text: &[u8]) -> Option<(usize, usize)> {
    let from = usize::from(text.starts_with(b"v"));
    let body = text.get(from..)?;
    let after_major = number(body).filter(|_| !body.starts_with(b"0"))?;
    let after_minor = number(after_major.strip_prefix(b".")?)?;
    let is_ended = after_minor
        .first()
        .is_some_and(|byte| !byte.is_ascii_digit());
    is_ended.then(|| (from, text.len().saturating_sub(after_minor.len())))
}

/// What follows the number that `text` starts with: `0`, or digits that
/// do not start with `0`.
fn number(text: &[u8]) -> Option<&[u8]> {
    let digits = text.iter().take_while(|byte| byte.is_ascii_digit()).count();
    let len = if text.starts_with(b"0") { 1 } else { digits };
    text.get(len..).filter(|_| len > 0)
}

/// Whether `text` names a toolchain as the `toolchain` directive wants
/// it: Go's `ToolchainRE`, `default` or a name that starts with `go1`.
pub fn is_toolchain(text: &[u8]) -> bool {
    let go1 = text.strip_prefix(b"go1");
    text == b"default" || go1.is_some_and(|rest| matches!(rest.first(), None | Some(b'.')))
}

/// Reads the token at `index` of the token list of `file` as a string,
/// as Go's `parseString`: a quoted token is unquoted, and the token in
/// the tree becomes the value, quoted only if it must be.
///
/// # Errors
///
/// Go's words for a bad quoted string, or for a quote in a bare one. The
/// token is then as it was.
pub fn string(file: &mut FileSyntax, index: usize) -> Result<Text, String> {
    let token = file.token(index);
    let bytes = file.text(token);
    if is_plain(bytes) {
        return Ok(token);
    }
    let value = if bytes.starts_with(b"\"") {
        // A value that is the text between the quotes needs no copy.
        let read = unquote_bytes(bytes).map_err(|error| error.to_string())?;
        let copied = (*read != *inner(bytes)).then(|| read.into_owned());
        let between = token.part(1, token.len() - 1);
        copied.map_or(between, |value| file.add_text(&value))
    } else if bytes.iter().any(|byte| matches!(byte, b'"' | b'\'' | b'`')) {
        return Err("unquoted string cannot contain quote".to_owned());
    } else {
        token
    };
    let quoted = auto_quote(file, value, token);
    file.set_token(index, quoted);
    Ok(value)
}

/// The token that `value` is in a line, as Go's `AutoQuote`: itself, or
/// in quotes where it must be. `known` is a text that may be that quoted
/// form already. Otherwise the form is added to the text of `file`.
pub fn auto_quote(file: &mut FileSyntax, value: Text, known: Text) -> Text {
    if !must_quote(file.text(value)) {
        return value;
    }
    let literal = quote_bytes(file.text(value));
    if literal.as_bytes() == file.text(known) {
        known
    } else {
        file.add_text(literal.as_bytes())
    }
}

/// A quoted token without its two quotes.
fn inner(token: &[u8]) -> &[u8] {
    token.get(1..token.len() - 1).unwrap_or_default()
}

/// How [`version`] takes a version.
#[derive(Clone, Copy, Debug)]
pub enum Form {
    /// As written: the versions of `retract`, which Go leaves alone.
    Written,
    /// As a semantic version, in its full form: `v1.2.0` for `v1.2`.
    Full,
    /// As [`Self::Full`], after the version fixer of the `go` command
    /// for the module at this path, see [`fix_version`].
    Fixed(Text),
}

/// Reads the token at `index` of the token list of `file` as a version,
/// as Go's `parseVersion`, in the `form` asked for, and makes the token
/// the value.
///
/// # Errors
///
/// The version and why it cannot be used.
pub fn version(file: &mut FileSyntax, index: usize, form: Form) -> Result<Text, InvalidVersion> {
    let token = file.token(index);
    let value = match string(file, index) {
        Ok(value) => value,
        Err(reason) => return Err(invalid(file.text(token), &reason)),
    };
    let value = if let Form::Fixed(path) = form {
        let written = file.text(value);
        let kept = fix_version(file.text(path), written)?.len();
        value.part(written.len() - kept, written.len())
    } else {
        value
    };
    let text = file.text(value);
    let fixed = if matches!(form, Form::Written) {
        value
    } else {
        let full = str::from_utf8(text).map_or_else(|_| "".into(), canonical_version);
        if full.is_empty() {
            return Err(invalid(text, "must be of the form v1.2.3"));
        }
        if text.starts_with(full.as_bytes()) {
            value.part(0, full.len())
        } else {
            let full = full.into_owned();
            file.add_text(full.as_bytes())
        }
    };
    file.set_token(index, fixed);
    Ok(fixed)
}

fn invalid(version: &[u8], reason: &str) -> InvalidVersion {
    InvalidVersion {
        version: version.into(),
        reason: reason.into(),
    }
}
