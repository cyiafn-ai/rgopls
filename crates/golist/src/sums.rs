//! The `go.sum` file of the main module, or the `go.work.sum` file of a
//! workspace with the `go.sum` file of each of its modules: the hashes
//! that everything the `go` command reads from the module cache is
//! checked against.

use std::collections::HashMap;

use sha256::digest;

use super::needs::{NeedsGo, Step};

/// The hash of a `go.mod` file with nothing in it, which Go passes over.
const EMPTY_GO_MOD: &str = "h1:G7mAYYxgmS0lVkHyy2hEOLQCFB0DlQFTMLWggykrydY=";

/// The kind of hash the `go` command knows: a SHA-256 hash of a list of
/// the hashes of files.
const KNOWN: &str = "h1:";

/// The letters of base64.
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// The lines of the `go.sum` files of a listing: Go's `sumState`.
#[derive(Debug, Default)]
pub struct Sums {
    /// The file that the `go` command would write: the `go.sum` file of
    /// the main module, or the `go.work.sum` file of a workspace.
    own: Lines,
    /// The `go.sum` files of the modules of a workspace.
    others: Vec<Lines>,
}

/// The hashes of the lines of one file by their first two words, in the
/// order of the file. The words are a module path and a version, with
/// `/go.mod` after the version for the hash of the `go.mod` file alone.
type Lines = HashMap<Box<str>, Vec<Box<str>>>;

/// The hashes of a kind the `go` command knows that `lines` has for
/// the line with the key `key`, in the order of the file.
fn known<'a>(lines: &'a Lines, key: &str) -> impl Iterator<Item = &'a str> + use<'a> {
    let all = lines.get(key).into_iter().flatten();
    let all = all.map(|hash| &**hash);
    all.filter(|hash| hash.starts_with(KNOWN))
}

/// Reads one file: Go's `readGoSum`. A line that does not have three
/// words stops the `go` command.
fn lines(data: &[u8]) -> Step<Lines> {
    let mut hashes = Lines::new();
    for line in data.split(|&byte| byte == b'\n') {
        let line = String::from_utf8_lossy(line);
        let mut words = line.split_whitespace();
        match (words.next(), words.next(), words.next(), words.next()) {
            (Some(path), Some(version), Some(hash), None) if hash != EMPTY_GO_MOD => {
                let line = hashes.entry(key(path, version).into()).or_default();
                line.push(hash.into());
            }
            (None, ..) | (Some(_), Some(_), Some(_), None) => {}
            (Some(_), ..) => return Err(NeedsGo::Stops),
        }
    }
    Ok(hashes)
}

/// The key of a line: its first two words.
fn key(path: &str, version: &str) -> String {
    format!("{path} {version}")
}

/// The base64 of `bytes`, with padding: Go's `base64.StdEncoding`.
fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3).saturating_mul(4));
    for chunk in bytes.chunks(3) {
        let mut word = 0_u32;
        for at in 0..3 {
            word = (word << 8) | chunk.get(at).copied().map_or(0, u32::from);
        }
        for at in 0..4_u32 {
            let six = usize::try_from((word >> (18 - 6 * at)) & 63).unwrap_or_default();
            let is_padding = usize::try_from(at).is_ok_and(|at| at > chunk.len());
            let letter = LETTERS.get(six).copied().map_or('=', char::from);
            out.push(if is_padding { '=' } else { letter });
        }
    }
    out
}

/// The hash that `go.sum` holds for a `go.mod` file with the contents
/// `data`: Go's `dirhash.Hash1` of the one file.
pub fn go_mod_hash(data: &[u8]) -> String {
    let list = format!("{}  go.mod\n", hexcode::encode(&digest(data)));
    format!("{KNOWN}{}", base64(&digest(list.as_bytes())))
}

/// Whether `text` has the length of a hash that the `go` command wrote:
/// Go's `isValidSum`.
pub fn is_hash_shaped(text: &str) -> bool {
    text.len() == EMPTY_GO_MOD.len() && !text.contains('\0')
}

impl Sums {
    /// Reads the file that the `go` command would write.
    pub(crate) fn parse(data: &[u8]) -> Step<Self> {
        Ok(Self {
            own: lines(data)?,
            others: Vec::new(),
        })
    }

    /// Reads the `go.sum` file of a module of a workspace as well.
    pub(crate) fn add(&mut self, data: &[u8]) -> Step<()> {
        self.others.push(lines(data)?);
        Ok(())
    }

    /// The known hashes of a module path and version in every file.
    fn known(&self, path: &str, version: &str) -> impl Iterator<Item = &str> + use<'_> {
        let key = key(path, version);
        let files = self.others.iter().chain([&self.own]);
        files.flat_map(move |file| known(file, &key))
    }

    /// Whether a file has a hash for a module path and version: Go's
    /// `HaveSum`.
    pub(crate) fn has(&self, path: &str, version: &str) -> bool {
        self.known(path, version).next().is_some()
    }

    /// Checks `hash`, which was made from what the module cache holds,
    /// against the files: Go's `haveModSumLocked` for a line that is
    /// there. In the file that the `go` command would write the first
    /// known hash decides. Where that file has none, every known hash
    /// of the other files must be this one. Another hash stops the `go`
    /// command.
    pub(crate) fn check(&self, path: &str, version: &str, hash: &str) -> Step<()> {
        let key = key(path, version);
        if let Some(first) = known(&self.own, &key).next() {
            return if first == hash {
                Ok(())
            } else {
                Err(NeedsGo::Stops)
            };
        }
        let mut others = self.others.iter().flat_map(|file| known(file, &key));
        let first = others.next();
        if first == Some(hash) && others.all(|other| other == hash) {
            Ok(())
        } else {
            Err(NeedsGo::Stops)
        }
    }

    /// The hash to show for a module path and version: Go's
    /// `RecordedSum`, which shows none where the files have two.
    pub(crate) fn recorded(&self, path: &str, version: &str) -> Option<&str> {
        let mut known = self.known(path, version);
        let first = known.next()?;
        known.all(|hash| hash == first).then_some(first)
    }
}

#[cfg(test)]
mod tests {
    use super::{EMPTY_GO_MOD, Sums, base64, go_mod_hash, is_hash_shaped};
    use crate::needs::NeedsGo;

    #[test]
    fn base64_pads_as_the_standard_says() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (plain, coded) in cases {
            assert_eq!(base64(plain.as_bytes()), coded, "{plain}");
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    #[test]
    fn hash_of_an_empty_go_mod_is_the_one_go_passes_over() {
        assert_eq!(go_mod_hash(b""), EMPTY_GO_MOD);
        assert_ne!(go_mod_hash(b"module x\n"), EMPTY_GO_MOD);
        assert!(is_hash_shaped(EMPTY_GO_MOD));
        assert!(!is_hash_shaped("h1:short"));
        assert!(!is_hash_shaped(&EMPTY_GO_MOD.replace('G', "\0")));
    }

    #[test]
    fn first_known_hash_of_a_line_decides() {
        let text = "x v1 h2:other\n\n \t\nx v1 h1:one\nx v1 h1:two\ny v1 h1:same\ny v1 h1:same\n";
        let sums = Sums::parse(text.as_bytes()).unwrap();
        assert!(sums.has("x", "v1") && sums.has("y", "v1"));
        assert!(!sums.has("x", "v2") && !sums.has("z", "v1"));
        assert_eq!(sums.check("x", "v1", "h1:one"), Ok(()));
        assert_eq!(sums.check("x", "v1", "h1:two"), Err(NeedsGo::Stops));
        assert_eq!(sums.check("z", "v1", "h1:one"), Err(NeedsGo::Stops));
        assert_eq!(sums.recorded("x", "v1"), None);
        assert_eq!(sums.recorded("y", "v1"), Some("h1:same"));
        assert_eq!(sums.recorded("z", "v1"), None);
    }

    /// The files of a workspace: the one that would be written and
    /// three of its modules.
    fn workspace() -> Sums {
        let mut sums = Sums::parse(b"x v1 h1:one\nx v1 h1:two\n").unwrap();
        sums.add(b"x v1 h1:two\ny v1 h1:one\n").unwrap();
        sums.add(b"y v1 h1:one\nz v1 h1:one\nw v1 h2:other\n")
            .unwrap();
        sums.add(b"z v1 h1:two\n").unwrap();
        sums
    }

    #[test]
    fn hashes_of_a_workspace_are_checked_in_every_file() {
        let sums = workspace();
        // The file that would be written decides alone where it has a hash.
        assert_eq!(sums.check("x", "v1", "h1:one"), Ok(()));
        assert_eq!(sums.check("x", "v1", "h1:two"), Err(NeedsGo::Stops));
        // The other files must agree.
        assert_eq!(sums.check("y", "v1", "h1:one"), Ok(()));
        assert_eq!(sums.check("y", "v1", "h1:two"), Err(NeedsGo::Stops));
        assert_eq!(sums.check("z", "v1", "h1:one"), Err(NeedsGo::Stops));
        assert_eq!(sums.check("z", "v1", "h1:two"), Err(NeedsGo::Stops));
        assert_eq!(sums.check("w", "v1", "h1:one"), Err(NeedsGo::Stops));
    }

    #[test]
    fn hashes_of_a_workspace_are_shown_where_every_file_agrees() {
        let mut sums = workspace();
        assert!(sums.has("y", "v1") && sums.has("z", "v1") && !sums.has("w", "v1"));
        assert_eq!(sums.recorded("x", "v1"), None);
        assert_eq!(sums.recorded("y", "v1"), Some("h1:one"));
        assert_eq!(sums.recorded("z", "v1"), None);
        assert_eq!(sums.add(b"junk\n").err(), Some(NeedsGo::Stops));
    }

    #[test]
    fn line_of_another_kind_counts_for_nothing() {
        let sums = Sums::parse(b"x v1 h2:other\n").unwrap();
        assert!(!sums.has("x", "v1"));
        let empty = format!("x v1/go.mod {EMPTY_GO_MOD}\n");
        assert!(!Sums::parse(empty.as_bytes()).unwrap().has("x", "v1/go.mod"));
    }

    #[test]
    fn line_without_three_words_stops_the_go_command() {
        for text in ["x\n", "x v1\n", "x v1 h1:one more\n", "x v1 h1:one\njunk"] {
            assert_eq!(
                Sums::parse(text.as_bytes()).err(),
                Some(NeedsGo::Stops),
                "{text}"
            );
        }
    }
}
