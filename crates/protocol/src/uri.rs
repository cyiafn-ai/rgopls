//! File URIs: gopls's `protocol.URIFromPath` and `DocumentURI.Path`.

use std::borrow::Cow;
use std::env;
use std::error::Error;
use std::fmt;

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
    if path.is_empty() {
        return String::new();
    }
    let path = if is_drive_path(path.as_bytes()) {
        let (drive, rest) = path.split_at(1);
        format!("/{}{rest}", drive.to_ascii_uppercase())
    } else if path.starts_with('/') {
        clean(path)
    } else {
        let here = env::current_dir().unwrap_or_default();
        clean(&format!("{}/{path}", here.display()))
    };
    let mut uri = String::with_capacity(SCHEME.len() + path.len());
    uri.push_str(SCHEME);
    for &byte in path.as_bytes() {
        if is_path_byte(byte) {
            uri.push(char::from(byte));
        } else {
            uri.push('%');
            uri.push(hex_digit(byte >> 4));
            uri.push(hex_digit(byte & 0xf));
        }
    }
    uri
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

/// `path` with every `%XX` replaced by the byte it stands for.
fn unescaped(path: &str) -> Result<Cow<'_, str>, UriError> {
    if !path.contains('%') {
        return Ok(Cow::Borrowed(path));
    }
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let Some((&[high, low], after)) = rest.split_first_chunk() else {
            return Err(UriError::BadEscape);
        };
        rest = after;
        let digits = hex_value(high).zip(hex_value(low));
        let (high, low) = digits.ok_or(UriError::BadEscape)?;
        bytes.push(high << 4 | low);
    }
    String::from_utf8(bytes)
        .map(Cow::Owned)
        .or(Err(UriError::BadEscape))
}

/// Whether `path` starts with a drive letter and a colon, as gopls's
/// `IsWindowsDrivePath`.
const fn is_drive_path(path: &[u8]) -> bool {
    matches!(path, [drive, b':', _, ..] if drive.is_ascii_alphabetic())
}

/// Whether Go's `net/url` leaves `byte` as it is in the path of a URL.
const fn is_path_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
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
        )
}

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

/// The shortest path that names what the absolute path `path` names
/// without looking at the file system, as Go's `filepath.Clean`: no empty
/// or `.` elements, and no `..` that an element before it can absorb.
fn clean(path: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for element in path.split('/') {
        match element {
            "" | "." => {}
            ".." => {
                kept.pop();
            }
            _ => kept.push(element),
        }
    }
    let mut cleaned = String::with_capacity(path.len());
    for element in kept {
        cleaned.push('/');
        cleaned.push_str(element);
    }
    if cleaned.is_empty() {
        cleaned.push('/');
    }
    cleaned
}
