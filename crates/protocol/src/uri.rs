//! File URIs: gopls's `protocol.URIFromPath`, `DocumentURI.Path` and
//! `ParseDocumentURI`.

use std::borrow::Cow;
use std::env;
use std::error::Error;
use std::fmt;

use gosyntax::literal::quote_bytes;

/// What starts every document URI.
const SCHEME: &str = "file://";

/// Why a URI names no file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UriError {
    /// The URI does not start with `file://`.
    NotAFile,
    /// The URI has a `%` that two hexadecimal digits do not follow, or its
    /// decoded path is not UTF-8.
    BadEscape,
}

impl fmt::Display for UriError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAFile => "only file URIs are supported",
            Self::BadEscape => "invalid URL escape",
        })
    }
}

impl Error for UriError {}

/// The `file://` URI of the file at `path`, as gopls's `URIFromPath`.
///
/// The path is made absolute and cleaned, and every byte that Go's `net/url`
/// escapes in a path is written as `%XX`. An empty path has an empty URI.
///
/// A path that starts with a drive letter and a colon is taken as a Windows
/// path whatever the system, as in gopls.
#[must_use]
pub fn uri_from_path(path: &str) -> String {
    let mut uri = String::new();
    push_uri(&mut uri, path);
    uri
}

/// Writes the URI of the file at `path` behind `uri`: what
/// [`uri_from_path`] gives, into a text that is there already, for
/// one who makes many.
pub fn push_uri(uri: &mut String, path: &str) {
    if path.is_empty() {
        return;
    }
    let path = if is_drive_path(path.as_bytes()) {
        let (drive, rest) = path.split_at(1);
        Cow::Owned(format!("/{}{rest}", drive.to_ascii_uppercase()))
    } else if path.starts_with('/') {
        gopath::cleaned(path)
    } else {
        let here = env::current_dir().unwrap_or_default();
        Cow::Owned(gopath::clean(&format!("{}/{path}", here.display())))
    };
    uri.reserve(SCHEME.len() + path.len());
    uri.push_str(SCHEME);
    // Most paths have no byte to escape.
    if path.bytes().all(is_path_byte) {
        uri.push_str(&path);
    } else {
        escape_into(uri, path.as_bytes());
    }
}

/// The path of the file a `file://` URI names, as gopls's
/// `DocumentURI.Path`. An empty URI has an empty path.
///
/// The path borrows from the URI unless the URI has an escape or names a
/// Windows drive.
///
/// # Errors
///
/// When the URI is not a `file` URI or an escape in it is malformed.
pub fn path_of(uri: &str) -> Result<Cow<'_, str>, UriError> {
    if uri.is_empty() {
        return Ok(Cow::Borrowed(""));
    }
    let rest = uri.strip_prefix(SCHEME).ok_or(UriError::NotAFile)?;
    let rest = rest.split_once('?').map_or(rest, |(rest, _query)| rest);
    let (_host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let path = unescaped(path)?;
    let on_drive = path
        .strip_prefix('/')
        .filter(|rest| is_drive_path(rest.as_bytes()))
        .map(|rest| {
            let (drive, rest) = rest.split_at(1);
            format!("{}{rest}", drive.to_ascii_uppercase())
        });
    Ok(on_drive.map_or(path, Cow::Owned))
}

/// The URI that names what `uri` names with the shortest path, as
/// gopls's `DocumentURI.Clean`. gopls keys what it remembers about a
/// file by this form.
///
/// The URI of no path is that of the working directory, as in gopls.
///
/// # Errors
///
/// When `uri` has no path: see [`path_of`].
pub fn cleaned(uri: &str) -> Result<String, UriError> {
    Ok(uri_from_path(&gopath::clean(&path_of(uri)?)))
}

/// The directory of the file that `uri` names, as gopls's
/// `DocumentURI.DirPath`: the path up to its last slash, cleaned, and
/// `.` for a path without a slash.
///
/// # Errors
///
/// When `uri` has no path: see [`path_of`].
pub fn dir_path(uri: &str) -> Result<String, UriError> {
    Ok(gopath::dir(&path_of(uri)?))
}

/// The last element of `path`, as Go's `filepath.Base`: `.` for no path
/// and `/` for a path of slashes alone.
#[must_use]
pub fn base(path: &str) -> &str {
    if path.is_empty() {
        return ".";
    }
    let path = path.trim_end_matches('/');
    match path.rsplit('/').next() {
        Some(last) if !last.is_empty() => last,
        _ => "/",
    }
}

/// `path` with every `%XX` replaced by the byte it stands for.
fn unescaped(path: &str) -> Result<Cow<'_, str>, UriError> {
    if !path.contains('%') {
        return Ok(Cow::Borrowed(path));
    }
    let bytes = unescaped_bytes(path.as_bytes()).or(Err(UriError::BadEscape))?;
    String::from_utf8(bytes)
        .map(Cow::Owned)
        .or(Err(UriError::BadEscape))
}

/// `path` with every `%XX` replaced by the byte it stands for, as Go's
/// `url.PathUnescape`, or what stands where an escape should: the `%`
/// and up to two bytes after it.
fn unescaped_bytes(path: &[u8]) -> Result<Vec<u8>, &[u8]> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path;
    while let Some((&byte, after)) = rest.split_first() {
        if byte != b'%' {
            bytes.push(byte);
            rest = after;
            continue;
        }
        let digits = after
            .split_first_chunk()
            .and_then(|(&[high, low], after)| Some((hex_value(high)?, hex_value(low)?, after)));
        let Some((high, low, after)) = digits else {
            return Err(rest.get(..3).unwrap_or(rest));
        };
        bytes.push(high << 4 | low);
        rest = after;
    }
    Ok(bytes)
}

/// Why a string an editor sent is no document URI. It is shown as Go
/// shows the error of gopls's `ParseDocumentURI`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError<'a> {
    /// The string does not start with `file://`.
    Scheme(&'a str),
    /// These bytes stand where an escape should.
    Escape(&'a [u8]),
}

impl fmt::Display for ParseError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scheme(text) => write!(f, "DocumentURI scheme is not 'file': {text}"),
            Self::Escape(bytes) => write!(f, "invalid URL escape {}", quote_bytes(bytes)),
        }
    }
}

impl Error for ParseError<'_> {}

/// The document URI that the string `text` of an editor names, as
/// gopls's `ParseDocumentURI` writes it.
///
/// That is with three slashes, a drive letter in upper case, and each
/// byte of the path escaped exactly when Go's `net/url` escapes it. An
/// empty string stays empty. The URI borrows `text` when it is written
/// that way already.
///
/// # Errors
///
/// When `text` does not start with `file://` or an escape in it is
/// malformed.
pub fn parse_document_uri(text: &str) -> Result<Cow<'_, str>, ParseError<'_>> {
    if text.is_empty() {
        return Ok(Cow::Borrowed(text));
    }
    let Some(rest) = text.strip_prefix(SCHEME) else {
        return Err(ParseError::Scheme(text));
    };
    let plain = |path: &str| path.bytes().all(is_path_byte);
    if rest.starts_with('/') && plain(rest) && !lower_drive(rest.as_bytes()) {
        return Ok(Cow::Borrowed(text));
    }
    let mut path = if rest.starts_with('/') {
        Vec::new()
    } else {
        vec![b'/']
    };
    path.append(&mut unescaped_bytes(rest.as_bytes()).map_err(ParseError::Escape)?);
    let mut uri = String::with_capacity(SCHEME.len() + path.len());
    uri.push_str(SCHEME);
    match *path.as_slice() {
        // Go takes the byte after the slash for a character, and
        // writes the character in upper case.
        [b'/', drive, b':', _, ..] if gounicode::is_letter(char::from(drive)) => {
            uri.push('/');
            let mut upper = [0; 4];
            let upper = simple_upper(char::from(drive)).encode_utf8(&mut upper);
            escape_into(&mut uri, upper.as_bytes());
            escape_into(&mut uri, path.get(2..).unwrap_or_default());
        }
        _ => escape_into(&mut uri, &path),
    }
    Ok(Cow::Owned(uri))
}

/// Whether the path of a URI names a drive with a letter that
/// [`parse_document_uri`] would change.
const fn lower_drive(path: &[u8]) -> bool {
    matches!(path, [b'/', drive, b':', _, ..] if drive.is_ascii_lowercase())
}

/// `ch` in upper case as Go's `unicode.ToUpper` maps it: to one
/// character, or to itself.
fn simple_upper(ch: char) -> char {
    let mut upper = ch.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(upper), None) => upper,
        _ => ch,
    }
}

/// Appends `path` with every byte that Go's `net/url` escapes in a path
/// written as `%XX`.
fn escape_into(uri: &mut String, path: &[u8]) {
    for &byte in path {
        if is_path_byte(byte) {
            uri.push(char::from(byte));
        } else {
            uri.push('%');
            uri.push(hex_digit(byte >> 4));
            uri.push(hex_digit(byte & 0xf));
        }
    }
}

/// Whether `path` starts with a drive letter and a colon, as gopls's
/// `IsWindowsDrivePath`.
const fn is_drive_path(path: &[u8]) -> bool {
    matches!(path, [drive, b':', _, ..] if drive.is_ascii_alphabetic())
}

/// Whether Go's `net/url` leaves `byte` as it is in the path of a URL.
const fn is_path_byte(byte: u8) -> bool {
    byte < 128 && PATH_BYTES >> byte & 1 == 1
}

/// The bytes that stay as they are in the path of a URL, each as the
/// bit of its number: all of them are ASCII.
const PATH_BYTES: u128 = {
    let (mut bytes, mut byte) = (0, 0_u8);
    while byte < 128 {
        let stays = byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_'
                    | b'.'
                    | b'~'
                    | b'$'
                    | b'&'
                    | b'+'
                    | b','
                    | b'/'
                    | b':'
                    | b';'
                    | b'='
                    | b'@'
            );
        if stays {
            bytes |= 1 << byte;
        }
        byte += 1;
    }
    bytes
};

/// The upper-case hexadecimal digit for a value under 16.
fn hex_digit(value: u8) -> char {
    char::from_digit(u32::from(value), 16)
        .unwrap_or('0')
        .to_ascii_uppercase()
}

/// The value of a hexadecimal digit.
fn hex_value(digit: u8) -> Option<u8> {
    let value = char::from(digit).to_digit(16)?;
    u8::try_from(value).ok()
}
