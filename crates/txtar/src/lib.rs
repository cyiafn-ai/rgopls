//! The txtar archive format: a comment, then files that each start with a
//! `-- name --` marker line. Every input parses; there are no syntax errors.
//!
//! This follows `golang.org/x/tools/txtar`, which the gopls tests are written
//! in, byte for byte.

use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The bytes that open a marker line.
const MARKER: &[u8] = b"-- ";
/// The bytes that close a marker line.
const MARKER_END: &[u8] = b" --";

/// A comment followed by files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Archive<'data> {
    /// The text before the first file marker.
    pub comment: Cow<'data, [u8]>,
    /// The files, in archive order.
    pub files: Vec<File<'data>>,
}

/// One file of an [`Archive`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File<'data> {
    /// The name between the dashes of the marker line, trimmed.
    pub name: Cow<'data, str>,
    /// The content, which ends in a newline unless it is empty.
    pub data: Cow<'data, [u8]>,
}

/// A marker line: the file name it gives and the bytes after the line.
struct Marker<'data> {
    name: Cow<'data, str>,
    rest: &'data [u8],
}

/// The bytes up to a marker line, and that marker when there is one.
struct Section<'data> {
    before: Cow<'data, [u8]>,
    marker: Option<Marker<'data>>,
}

/// Parses the serialized form of an archive, borrowing from `data` wherever
/// the bytes can be used as they are.
#[must_use]
pub fn parse(data: &[u8]) -> Archive<'_> {
    let first = next_section(data);
    let mut files = Vec::new();
    let mut marker = first.marker;
    while let Some(Marker { name, rest }) = marker {
        let section = next_section(rest);
        let data = section.before;
        files.push(File { name, data });
        marker = section.marker;
    }
    let comment = first.before;
    Archive { comment, files }
}

/// Serializes an archive. Content that does not end in a newline gains one.
#[must_use]
pub fn format(archive: &Archive<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    push_with_newline(&mut out, &archive.comment);
    for file in &archive.files {
        out.extend_from_slice(MARKER);
        out.extend_from_slice(file.name.as_bytes());
        out.extend_from_slice(MARKER_END);
        out.push(b'\n');
        push_with_newline(&mut out, &file.data);
    }
    out
}

/// Every file under `dir`, at any depth, sorted by path. The gopls tests
/// keep one archive per file in a directory tree, and this lists them.
///
/// # Errors
///
/// Returns the first error from reading a directory.
pub fn files_under(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut pending = vec![dir.to_path_buf()];
    let mut files = Vec::new();
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                pending.push(entry.path());
            } else {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Splits `data` at the first marker line.
fn next_section(data: &[u8]) -> Section<'_> {
    let mut line_start = 0;
    while let Some(candidate) = data.get(line_start..) {
        if let Some(marker) = marker_line(candidate) {
            let before = Cow::Borrowed(data.get(..line_start).unwrap_or_default());
            let marker = Some(marker);
            return Section { before, marker };
        }
        match candidate.iter().position(|&byte| byte == b'\n') {
            Some(newline) => line_start += newline + 1,
            None => break,
        }
    }
    let before = with_final_newline(data);
    Section {
        before,
        marker: None,
    }
}

/// The marker, if `data` begins with a marker line.
fn marker_line(data: &[u8]) -> Option<Marker<'_>> {
    let (line, rest) = match data.iter().position(|&byte| byte == b'\n') {
        Some(newline) => {
            let (line, rest) = data.split_at_checked(newline)?;
            (line.strip_suffix(b"\r").unwrap_or(line), rest.get(1..)?)
        }
        None => (data, &[][..]),
    };
    if line.len() < MARKER.len() + MARKER_END.len() {
        return None;
    }
    let name = line.strip_prefix(MARKER)?.strip_suffix(MARKER_END)?;
    let name = match String::from_utf8_lossy(name) {
        Cow::Borrowed(text) => Cow::Borrowed(text.trim()),
        Cow::Owned(text) => Cow::Owned(text.trim().to_owned()),
    };
    (!name.is_empty()).then_some(Marker { name, rest })
}

/// `data`, with a newline added if it is not empty and lacks a final one.
fn with_final_newline(data: &[u8]) -> Cow<'_, [u8]> {
    if data.last().is_none_or(|&byte| byte == b'\n') {
        return Cow::Borrowed(data);
    }
    let mut owned = Vec::with_capacity(data.len() + 1);
    push_with_newline(&mut owned, data);
    Cow::Owned(owned)
}

/// Appends `data` to `out`, then a newline if `data` lacks a final one.
fn push_with_newline(out: &mut Vec<u8>, data: &[u8]) {
    out.extend_from_slice(data);
    if data.last().is_some_and(|&byte| byte != b'\n') {
        out.push(b'\n');
    }
}

#[cfg(test)]
mod tests {
    //! The cases of upstream's `archive_test.go`.

    use std::borrow::Cow;
    use std::fs;
    use std::path::Path;

    use super::{Archive, File, files_under, format, parse};

    fn archive<'data>(comment: &'data str, files: &[(&'data str, &'data str)]) -> Archive<'data> {
        Archive {
            comment: Cow::Borrowed(comment.as_bytes()),
            files: files
                .iter()
                .map(|&(name, data)| File {
                    name: Cow::Borrowed(name),
                    data: Cow::Borrowed(data.as_bytes()),
                })
                .collect(),
        }
    }

    fn assert_parses_to(text: &str, want: &Archive<'_>) {
        let parsed = parse(text.as_bytes());
        assert_eq!(&parsed, want, "parse");
        let formatted = format(&parsed);
        assert_eq!(&parse(&formatted), want, "parse after format");
    }

    #[test]
    fn parse_basic() {
        let text = "comment1\ncomment2\n-- file1 --\nFile 1 text.\n-- foo ---\n\
                    More file 1 text.\n-- file 2 --\nFile 2 text.\n-- empty --\n-- noNL --\n\
                    hello world\n-- empty filename line --\nsome content\n-- --";
        let want = archive(
            "comment1\ncomment2\n",
            &[
                ("file1", "File 1 text.\n-- foo ---\nMore file 1 text.\n"),
                ("file 2", "File 2 text.\n"),
                ("empty", ""),
                ("noNL", "hello world\n"),
                ("empty filename line", "some content\n-- --\n"),
            ],
        );
        assert_parses_to(text, &want);
    }

    #[test]
    fn parse_crlf() {
        let want = archive("comment\r\n", &[("file", "data\r\n")]);
        assert_parses_to("comment\r\n-- file --\r\ndata\r\n", &want);
    }

    #[test]
    fn parse_utf8_and_comment() {
        let text = "# This is a test comment\n-- hello.txt --\nHello\n-- unicode.txt --\nGo语言\n";
        let want = archive(
            "# This is a test comment\n",
            &[("hello.txt", "Hello\n"), ("unicode.txt", "Go语言\n")],
        );
        assert_parses_to(text, &want);
    }

    #[test]
    fn format_basic() {
        let input = archive(
            "comment1\ncomment2\n",
            &[
                ("file1", "File 1 text.\n-- foo ---\nMore file 1 text.\n"),
                ("file 2", "File 2 text.\n"),
                ("empty", ""),
                ("noNL", "hello world"),
            ],
        );
        let want = "comment1\ncomment2\n-- file1 --\nFile 1 text.\n-- foo ---\n\
                    More file 1 text.\n-- file 2 --\nFile 2 text.\n-- empty --\n-- noNL --\n\
                    hello world\n";
        assert_eq!(String::from_utf8_lossy(&format(&input)), want, "format");
    }

    #[test]
    fn every_upstream_marker_test_parses_and_survives_a_round_trip() {
        let root = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../third_party/gopls/marker/testdata"
        );
        let paths = files_under(Path::new(root)).unwrap();
        assert_eq!(paths.len(), 408, "the number of upstream marker tests");
        for path in paths {
            let data = fs::read(&path).unwrap();
            let parsed = parse(&data);
            assert!(!parsed.files.is_empty(), "{} has no files", path.display());
            let reparsed_matches = parse(&format(&parsed)) == parsed;
            assert!(
                reparsed_matches,
                "{} changed in a round trip",
                path.display()
            );
        }
    }
}
