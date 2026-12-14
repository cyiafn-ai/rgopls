//! The names of characters: `golang.org/x/text/unicode/runenames`, as
//! the Go that gopls v0.24.0 is built with reads them (Unicode 17.0.0).
//!
//! `names.bin` holds them front-coded, 416 KiB for 297,334 characters.
//! It is read once, at the first name asked for. `tools/gennames` writes
//! the file and documents its format.

use std::sync::OnceLock;

use crate::table::{take, varint};

/// The names, packed.
static PACKED: &[u8] = include_bytes!("names.bin");

/// A range of characters that share one name.
struct Shared {
    first: u32,
    last: u32,
    name: &'static str,
}

/// The names, read.
#[derive(Default)]
struct Names {
    /// The ranges of shared names, in the order of their characters.
    shared: Vec<Shared>,
    /// The characters with a name of their own, in order.
    singles: Vec<u32>,
    /// Where the name of each of them ends in `text`.
    ends: Vec<usize>,
    /// Their names, one after another.
    text: String,
}

impl Names {
    /// Reads the packed names.
    fn read(mut bytes: &'static [u8]) -> Option<Self> {
        let mut names = Self::default();
        names.read_shared(&mut bytes)?;
        names.read_singles(&mut bytes)?;
        Some(names)
    }

    /// Takes a length byte and that many bytes of text off `bytes`.
    fn text(bytes: &mut &'static [u8]) -> Option<&'static str> {
        let len = take(bytes, 1)?.first().copied()?;
        std::str::from_utf8(take(bytes, usize::from(len))?).ok()
    }

    fn read_shared(&mut self, bytes: &mut &'static [u8]) -> Option<()> {
        for _ in 0..varint(bytes)? {
            let first = varint(bytes)?;
            let last = first.checked_add(varint(bytes)?)?;
            let name = Self::text(bytes)?;
            self.shared.push(Shared { first, last, name });
        }
        Some(())
    }

    fn read_singles(&mut self, bytes: &mut &'static [u8]) -> Option<()> {
        let mut code: Option<u32> = None;
        let mut start: usize = 0;
        while !bytes.is_empty() {
            let gap = varint(bytes)?;
            let next = code.map_or(Some(gap), |code| code.checked_add(gap)?.checked_add(1))?;
            let kept = usize::from(take(bytes, 1)?.first().copied()?);
            let from = self.text.len();
            let shared = start..start.checked_add(kept)?;
            self.text.get(shared.clone())?;
            self.text.extend_from_within(shared);
            self.text.push_str(Self::text(bytes)?);
            start = from;
            self.singles.push(next);
            self.ends.push(self.text.len());
            code = Some(next);
        }
        Some(())
    }

    /// The name of `ch`, or the empty text.
    fn of(&self, ch: char) -> &str {
        let code = u32::from(ch);
        if let Ok(at) = self.singles.binary_search(&code) {
            let start = at.checked_sub(1).and_then(|before| self.ends.get(before));
            let start = start.copied().unwrap_or(0);
            let end = self.ends.get(at).copied().unwrap_or(0);
            return self.text.get(start..end).unwrap_or_default();
        }
        let after = self.shared.partition_point(|shared| shared.first <= code);
        let shared = after.checked_sub(1).and_then(|at| self.shared.get(at));
        shared
            .filter(|shared| code <= shared.last)
            .map_or("", |shared| shared.name)
    }
}

/// The name of `ch` in the Unicode Character Database, as x/text's
/// `runenames.Name` gives it.
///
/// It is the empty text for a character without one, and a name in angle brackets, such as `<control>` or
/// `<CJK Ideograph>`, for a character that shares it with others.
#[must_use]
pub fn name(ch: char) -> &'static str {
    static NAMES: OnceLock<Names> = OnceLock::new();
    NAMES
        .get_or_init(|| Names::read(PACKED).unwrap_or_default())
        .of(ch)
}

#[cfg(test)]
mod tests {
    use super::name;

    /// The FNV-1a hash, 64 bits, of `bytes`.
    fn fnv(hash: u64, bytes: &[u8]) -> u64 {
        bytes.iter().fold(hash, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    #[test]
    fn every_name_is_that_of_go() {
        // What `go run . -census` in tools/gennames prints.
        let (mut count, mut hash) = (0, 0xcbf2_9ce4_8422_2325);
        for ch in (0..=0x10_ffff).filter_map(char::from_u32) {
            let name = name(ch);
            if !name.is_empty() {
                count += 1;
                hash = fnv(hash, format!("{:X};{name}\n", u32::from(ch)).as_bytes());
            }
        }
        assert_eq!((count, hash), (297_334, 13_079_564_868_837_513_514));
    }

    #[test]
    fn names_are_found() {
        assert_eq!(name('a'), "LATIN SMALL LETTER A");
        assert_eq!(name('\0'), "<control>");
        assert_eq!(name('\u{0100}'), "LATIN CAPITAL LETTER A WITH MACRON");
        assert_eq!(name('\u{4e2d}'), "<CJK Ideograph>");
        assert_eq!(name('\u{1f600}'), "GRINNING FACE");
        assert_eq!(name('\u{378}'), "");
        assert_eq!(name('\u{10ffff}'), "");
    }
}
