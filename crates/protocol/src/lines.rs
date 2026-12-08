//! Where the lines of a file start: the table a `Mapper` converts with.

/// The top bit of each of eight bytes.
const TOPS: u64 = 0x8080_8080_8080_8080;
/// Eight line feeds.
const FEEDS: u64 = 0x0a0a_0a0a_0a0a_0a0a;

/// Where the lines of a file start.
///
/// A file that is open in an editor keeps one and brings it up to date
/// with [`Lines::replaced`] after each edit, which reads the new bytes
/// only. [`Lines::of`] reads the whole file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines {
    /// The offset of the first byte of each line. The first is 0, and the
    /// text after the last `\n` is a line even when it is empty.
    starts: Vec<u32>,
    /// Whether a byte may be outside ASCII. If none is, a column is a
    /// byte count. It stays set when an edit takes the last such byte
    /// away, which costs time and changes no answer.
    non_ascii: bool,
}

impl Lines {
    /// The lines of a file with the bytes `content`.
    ///
    /// Offsets are `u32` in the table, so lines that start past the first
    /// 4 GiB are not found.
    #[must_use]
    pub fn of(content: &[u8]) -> Self {
        let mut starts = vec![0];
        let non_ascii = scan(content, 0, &mut starts);
        Self { starts, non_ascii }
    }

    /// The offset of the first byte of each line.
    #[must_use]
    pub fn starts(&self) -> &[u32] {
        &self.starts
    }

    /// Whether a column of the file is a byte count: no byte is outside
    /// ASCII.
    #[must_use]
    pub const fn is_ascii(&self) -> bool {
        !self.non_ascii
    }

    /// Brings the table up to date with an edit. `content` is the file
    /// after the edit, which put `len` bytes at `start` in place of the
    /// bytes from `start` up to `end`.
    ///
    /// Only the new bytes are read. The starts of the lines after them
    /// move by the difference in length.
    pub fn replaced(&mut self, content: &[u8], start: usize, end: usize, len: usize) {
        let after = start.checked_add(len);
        let fresh = after.and_then(|after| content.get(start..after));
        // How long the file was before the edit.
        let before = content.len().checked_add(end).zip(after);
        let before = before.and_then(|(sum, after)| sum.checked_sub(after));
        let (Some(fresh), Some(from), Some(to), Some(added), Some(_)) = (
            fresh,
            small(start),
            small(end).filter(|_| start <= end),
            small(len),
            before.and_then(small),
        ) else {
            // An edit that is none, or a file too long for the table to
            // be exact about.
            *self = Self::of(content);
            return;
        };
        let first = self.starts.partition_point(|&line| line <= from);
        let last = self.starts.partition_point(|&line| line <= to);
        let mut new = Vec::new();
        self.non_ascii |= scan(fresh, start, &mut new);
        let moved = first + new.len();
        self.starts.splice(first..last, new);
        let removed = to - from;
        if added != removed {
            // No line starts past the end of a file under 4 GiB, so the
            // sum is exact though a step of it may wrap.
            for line in self.starts.iter_mut().skip(moved) {
                *line = line.wrapping_sub(removed).wrapping_add(added);
            }
        }
    }
}

/// Adds to `starts` the offset after each line feed of `text`, whose
/// first byte is at `base` in its file, and tells whether a byte of
/// `text` is outside ASCII. It reads eight bytes at a time.
fn scan(text: &[u8], base: usize, starts: &mut Vec<u32>) -> bool {
    let (words, rest) = text.as_chunks::<8>();
    let mut seen = 0;
    let mut at = base;
    for word in words {
        let word = u64::from_le_bytes(*word);
        seen |= word;
        // A byte of `other` is zero where `word` has a line feed, and
        // `feeds` has the top bit of exactly those bytes.
        let other = word ^ FEEDS;
        let mut feeds = !(((other & !TOPS) + !TOPS) | other | !TOPS);
        while feeds != 0 {
            let byte = usize::try_from(feeds.trailing_zeros() / 8).unwrap_or_default();
            starts.push(clamped(at + byte + 1));
            feeds &= feeds - 1;
        }
        at += 8;
    }
    let mut non_ascii = seen & TOPS != 0;
    for (index, &byte) in rest.iter().enumerate() {
        if byte == b'\n' {
            starts.push(clamped(at + index + 1));
        } else if !byte.is_ascii() {
            non_ascii = true;
        }
    }
    non_ascii
}

/// An offset as the table holds it, if the table can.
fn small(offset: usize) -> Option<u32> {
    u32::try_from(offset).ok()
}

/// An offset as the table holds it: one past 4 GiB is the largest the
/// table can hold.
fn clamped(offset: usize) -> u32 {
    small(offset).unwrap_or(u32::MAX)
}
