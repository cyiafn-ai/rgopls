//! The words that the text of a comment is scanned for: URLs, Go
//! identifiers and import paths.

use gounicode::{decode_first, is_letter, is_upper};

/// Whether `scheme` is a URL scheme that Go links.
pub fn is_scheme(scheme: &[u8]) -> bool {
    const SCHEMES: [&[u8]; 7] = [
        b"file", b"ftp", b"gopher", b"http", b"https", b"mailto", b"nntp",
    ];
    SCHEMES.contains(&scheme)
}

/// Whether the byte can be in the host of a URL, as in
/// `user@[::1]:8080`.
const fn is_host(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'@' | b'-' | b'.' | b'[' | b']' | b':')
}

/// Whether the byte is punctuation that a URL can have inside but does
/// not end in, so that the period after a URL is not part of it.
const fn is_punct(byte: u8) -> bool {
    matches!(byte, b'.' | b',' | b':' | b';' | b'?' | b'!')
}

/// Whether the byte can be in the path of a URL, punctuation aside.
fn is_path(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"$'()*+&#=@~_/-[]{}%".contains(&byte)
}

/// The length of the scheme that `text` starts with, if `://` follows.
fn scheme_len(text: &[u8]) -> Option<usize> {
    // The longest scheme has six letters.
    let colon = text.iter().take(7).position(|&byte| byte == b':')?;
    let (scheme, rest) = text.split_at_checked(colon)?;
    (rest.starts_with(b"://") && is_scheme(scheme)).then_some(colon)
}

/// Where the host that starts at `start` ends. It starts and ends with
/// a byte that is not punctuation.
fn host_end(text: &[u8], start: usize) -> Option<usize> {
    let host = text.get(start..)?.iter().take_while(|&&byte| is_host(byte));
    let mut solid = host.enumerate().filter(|&(_, &byte)| !is_punct(byte));
    let (first, _) = solid.next().filter(|&(at, _)| at == 0)?;
    let last = solid.last().map_or(first, |(at, _)| at);
    Some(start + last + 1)
}

/// Where the path that starts at `start` ends: the longest run of path
/// bytes in which every bracket is closed and that does not end in
/// punctuation.
fn path_end(text: &[u8], start: usize) -> usize {
    let mut open = Vec::new();
    let mut end = start;
    for (at, &byte) in text.iter().enumerate().skip(start) {
        if is_punct(byte) {
            continue;
        }
        if !is_path(byte) {
            break;
        }
        match byte {
            b'(' => open.push(b')'),
            b'{' => open.push(b'}'),
            b'[' => open.push(b']'),
            b')' | b'}' | b']' if open.pop() != Some(byte) => break,
            _ => {}
        }
        if open.is_empty() {
            end = at + 1;
        }
    }
    end
}

/// The length of the URL that `text` starts with, Go's `autoURL`: a
/// scheme, `://`, a host and the longest path that looks like part of it.
pub fn auto_url(text: &[u8]) -> Option<usize> {
    let scheme = scheme_len(text)?;
    host_end(text, scheme + 3).map(|host| path_end(text, host))
}

/// The length of the Go identifier that `text` starts with, 0 if it
/// starts with none. Go's `ident`.
pub fn ident(text: &[u8]) -> usize {
    let mut len = 0;
    while let Some((ch, size)) = decode_first(text.get(len..).unwrap_or_default()) {
        let part = if ch.is_ascii() {
            ch == '_' || ch.is_ascii_alphabetic() || (len > 0 && ch.is_ascii_digit())
        } else {
            is_letter(ch)
        };
        if !part {
            break;
        }
        len += size;
    }
    len
}

/// Whether `text` is an exported Go identifier, such as `Name`.
pub fn is_name(text: &[u8]) -> bool {
    let upper = decode_first(text).is_some_and(|(ch, _)| is_upper(ch));
    upper && ident(text) == text.len()
}

/// Whether `path` is a valid import path, Go's `validImportPath`: no
/// `-` at its start, and elements between slashes that are not empty,
/// do not start or end with a period, and have only ASCII letters,
/// digits and `-._~+`.
pub fn valid_import_path(path: &[u8]) -> bool {
    let valid = |element: &[u8]| {
        let plain = |byte: &u8| byte.is_ascii_alphanumeric() || b"-._~+".contains(byte);
        !element.is_empty()
            && !element.starts_with(b".")
            && !element.ends_with(b".")
            && element.iter().all(plain)
    };
    !path.starts_with(b"-") && path.split(|&byte| byte == b'/').all(valid)
}

#[cfg(test)]
mod tests {
    use super::auto_url;

    /// The length of the URL that Go's parser links at the start of a
    /// text, 0 if it links none there, and after a space the text.
    const URLS: [&str; 28] = [
        "12 http://[::1]",
        "11 http://[::1",
        "9 http://x] y",
        "19 http://a.b:c@d-e_f/",
        "7 ftp://x",
        "0 ftp://",
        "11 http://x.''",
        "12 http://x.y.z... and",
        "12 http://x/a.b, c",
        "13 http://x/a''b c",
        "13 http://x/(a)b) c",
        "19 http://x/[a{b}(c)]d e",
        "9 http://x/[a{b](c)}d",
        "23 http://x:8080/a?b=c&d#e. f",
        "26 https://u@[::1]:80/~a/$b;c!",
        "14 mailto://a@b.c,",
        "11 gopher://x/((a)",
        "18 nntp://x/a(b(c)d)e)f",
        "20 file://x/a%20b+c*d=e",
        "0 http://.x",
        "8 http://x",
        "12 http://x-.-/",
        "0 ssh://x/a",
        "0 http:/x/a",
        "11 http://x/a/ b",
        "9 http://x/\u{e9}",
        "0 http://\u{e9}",
        "30 https://go.dev/issue/1?q=(a,b).",
    ];

    /// The comment printer writes a URL as it is, so it shows where a URL
    /// ends only by the quotes after it. Whoever needs the links
    /// themselves needs every end to be Go's.
    #[test]
    fn a_url_ends_where_go_ends_it() {
        for case in URLS {
            let (length, text) = case.split_once(' ').unwrap();
            let found = auto_url(text.as_bytes()).unwrap_or(0);
            assert_eq!(found.to_string(), length, "{text}");
        }
    }
}
