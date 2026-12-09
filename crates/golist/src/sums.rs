//! The `go.sum` file of the main module: the hashes that everything the
//! `go` command reads from the module cache is checked against.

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

/// The lines of a `go.sum` file.
#[derive(Debug, Default)]
pub struct Sums {
    /// The hashes of each line's first two words, in the order of the
    /// file. The words are a module path and a version, with `/go.mod`
    /// after the version for the hash of the `go.mod` file alone.
    hashes: Lines,
}

/// The hashes of lines by their first two words.
type Lines = HashMap<Box<str>, Vec<Box<str>>>;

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
    /// Reads a `go.sum` file: Go's `readGoSum`. A line that does not
    /// have three words stops the `go` command.
    pub(crate) fn parse(data: &[u8]) -> Step<Self> {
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
        Ok(Self { hashes })
    }

    /// The known hashes of a module path and version, in the order of
    /// the file.
    fn known(&self, path: &str, version: &str) -> impl Iterator<Item = &str> {
        let all = self.hashes.get(key(path, version).as_str());
        let all = all.into_iter().flatten().map(|hash| &**hash);
        all.filter(|hash| hash.starts_with(KNOWN))
    }

    /// Whether the file has a hash for a module path and version: Go's
    /// `HaveSum`.
    pub(crate) fn has(&self, path: &str, version: &str) -> bool {
        self.known(path, version).next().is_some()
    }

    /// Checks `hash`, which was made from what the module cache holds,
    /// against the file: Go's `checkModSum` for a line that is there.
    /// The first known hash decides, and another hash than that stops
    /// the `go` command.
    pub(crate) fn check(&self, path: &str, version: &str, hash: &str) -> Step<()> {
        match self.known(path, version).next() {
            Some(first) if first == hash => Ok(()),
            Some(_) | None => Err(NeedsGo::Stops),
        }
    }

    /// The hash to show for a module path and version: Go's
    /// `RecordedSum`, which shows none where the file has two.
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
