//! Tests of the line table: a scan against the plain reading of a text,
//! and a table kept up to date through edits against a scan of the
//! edited text.

use std::iter;

use crate::{Lines, Mapper};

/// Where the lines of `text` start, read a byte at a time.
fn plain(text: &[u8]) -> Vec<u32> {
    let after = |(at, _): (usize, &u8)| u32::try_from(at + 1).unwrap_or(u32::MAX);
    let feeds = text.iter().enumerate().filter(|&(_, &byte)| byte == b'\n');
    iter::once(0).chain(feeds.map(after)).collect()
}

/// Numbers that look random and are the same on every run.
struct Dice(u64);

impl Dice {
    /// A number below `sides`, or 0 for no sides.
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let sides = u64::try_from(sides).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.0 % sides).unwrap_or_default()
    }

    /// A short text of letters, line ends and one character outside
    /// ASCII, more often empty or one byte than long.
    fn text(&mut self) -> Vec<u8> {
        const PIECES: [&[u8]; 6] = [b"a", b"\n", b"\r\n", "\u{e9}".as_bytes(), b"\n\n", b"xyz"];
        let len = [0, 1, 1, 2, 9, 40].get(self.roll(6)).copied().unwrap_or(0);
        let piece = |dice: &mut Self| PIECES.get(dice.roll(6)).copied().unwrap_or_default();
        let mut text = Vec::new();
        for _ in 0..len {
            text.extend_from_slice(piece(self));
        }
        text
    }
}

#[test]
fn a_scan_finds_the_line_feeds_wherever_they_are() {
    // A line feed at each place of a word of eight bytes and of the
    // bytes after the last whole word, alone and beside others.
    let mut text = b"0123456789abcdefghijklm".to_vec();
    for at in 0..text.len() {
        for width in 1..4 {
            let mut fed = text.clone();
            for byte in fed.iter_mut().skip(at).take(width) {
                *byte = b'\n';
            }
            let lines = Lines::of(&fed);
            assert_eq!(lines.starts(), plain(&fed), "{at} {width}");
            assert!(lines.is_ascii(), "{at} {width}");
        }
    }
    // A byte outside ASCII at each place, and bytes that only look like
    // a line feed in seven of their bits.
    for at in 0..text.len() {
        let mut odd = text.clone();
        if let Some(byte) = odd.get_mut(at) {
            *byte = 0x8a;
        }
        let lines = Lines::of(&odd);
        assert_eq!(lines.starts(), [0], "{at}");
        assert!(!lines.is_ascii(), "{at}");
    }
    text.clear();
    assert_eq!(Lines::of(&text).starts(), [0]);
}

#[test]
fn an_edited_table_is_the_table_of_the_edited_text() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut text = b"package a\n\nfunc f() {\r\n}\n".to_vec();
    let mut lines = Lines::of(&text);
    for round in 0..20_000 {
        let start = dice.roll(text.len() + 1);
        let end = (start + dice.roll(12)).min(text.len());
        let new = dice.text();
        text.splice(start..end, new.iter().copied());
        lines.replaced(&text, start, end, new.len());
        let scanned = Lines::of(&text);
        assert_eq!(lines.starts(), scanned.starts(), "round {round}");
        // The edited table may take a text for one with bytes outside
        // ASCII when the last of them is gone, and never the other way.
        assert!(scanned.is_ascii() || !lines.is_ascii(), "round {round}");
        let offset = dice.roll(text.len() + 1);
        assert_eq!(
            Mapper::with_lines(&text, &lines).offset_position(offset),
            Mapper::new(&text).offset_position(offset),
            "round {round}"
        );
        if text.len() > 4_000 {
            text.truncate(100);
            lines = Lines::of(&text);
        }
    }
}

#[test]
fn an_edit_that_is_none_reads_the_whole_text() {
    let text = b"one\ntwo\nthree";
    let scanned = Lines::of(text);
    // The start after the end, new bytes past the end of the text, and
    // more bytes taken away than the text before could have had.
    for (start, end, len) in [(5, 2, 0), (10, 2, 0), (10, 10, 9), (2, usize::MAX - 2, 1)] {
        let mut lines = Lines::of(b"x\ny\nz\n\n\n\n");
        lines.replaced(text, start, end, len);
        assert_eq!(lines, scanned, "{start} {end} {len}");
    }
}
