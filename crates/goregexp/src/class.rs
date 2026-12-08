//! Sets of characters, held as ranges of code points.
//!
//! A port of the class half of Go's `regexp/syntax/parse.go`. Code points
//! are `u32`, not `char`, because a Go pattern may name a surrogate such as
//! `\x{D800}`. No input ever matches one.

use std::ops::RangeInclusive;

/// The largest code point.
pub const MAX: u32 = 0x0010_ffff;

/// An inclusive range of code points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Range {
    /// The first code point.
    pub low: u32,
    /// The last code point.
    pub high: u32,
}

impl Range {
    /// The range from `low` to `high`.
    pub const fn new(low: u32, high: u32) -> Self {
        Self { low, high }
    }

    /// Whether the two ranges overlap or touch, so that one range covers
    /// both.
    const fn joins(self, other: Self) -> bool {
        self.low <= other.high.saturating_add(1) && other.low <= self.high.saturating_add(1)
    }
}

/// The first and the last character of a range in a named class.
type Chars = [char; 2];

/// A named set of ASCII characters, such as `\d` or `[:^alpha:]`.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    /// Whether the name stands for every character outside `ranges`.
    pub negated: bool,
    /// The characters, sorted.
    pub ranges: &'static [Chars],
}

/// A set of characters. Building one appends ranges in any order;
/// [`Class::clean`] then sorts and merges them, and only a clean class
/// can be negated or compiled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Class {
    ranges: Vec<Range>,
}

impl Class {
    /// A clean class with the one range `low` to `high`.
    pub fn of(low: u32, high: u32) -> Self {
        Self {
            ranges: vec![Range::new(low, high)],
        }
    }

    /// The class of one character and, if `fold` is set, its case variants.
    pub fn literal(code: u32, fold: bool) -> Self {
        let mut class = Self::default();
        class.push_literal(code, fold);
        class.clean();
        class
    }

    /// The ranges. Sorted and disjoint once the class is clean.
    pub fn ranges(&self) -> &[Range] {
        &self.ranges
    }

    /// Adds the range `low` to `high`. It widens one of the last two ranges
    /// when it joins one, which keeps a folded alphabet to two ranges while
    /// it is built.
    pub fn push(&mut self, low: u32, high: u32) {
        let added = Range::new(low, high);
        let joined = self
            .ranges
            .iter_mut()
            .rev()
            .take(2)
            .find(|range| range.joins(added));
        if let Some(range) = joined {
            range.low = range.low.min(low);
            range.high = range.high.max(high);
        } else {
            self.ranges.push(added);
        }
    }

    /// Adds one character and, if `fold` is set, its case variants.
    pub fn push_literal(&mut self, code: u32, fold: bool) {
        if fold {
            self.push_folded(code, code);
        } else {
            self.push(code, code);
        }
    }

    /// Adds the range `low` to `high` and the case variants of each member.
    pub fn push_folded(&mut self, low: u32, high: u32) {
        self.push(low, high);
        let mut from = low;
        // Only the members that have case variants are visited, which is
        // few even in a range of every letter.
        while let Some(start) = gounicode::next_folding(from).filter(|&ch| u32::from(ch) <= high) {
            let mut variant = gounicode::simple_fold(start);
            while variant != start {
                self.push(u32::from(variant), u32::from(variant));
                variant = gounicode::simple_fold(variant);
            }
            from = u32::from(start) + 1;
        }
    }

    /// Adds every range of `ranges`.
    pub fn extend(&mut self, ranges: &[Range]) {
        for range in ranges {
            self.push(range.low, range.high);
        }
    }

    /// Adds every code point that the sorted, disjoint `ranges` leave out.
    pub fn extend_negated(&mut self, ranges: &[Range]) {
        let mut next = 0;
        for range in ranges {
            if next < range.low {
                self.push(next, range.low - 1);
            }
            next = range.high + 1;
        }
        if next <= MAX {
            self.push(next, MAX);
        }
    }

    /// The clean class of `ranges`, with the case variants of its members
    /// if `fold` is set.
    pub fn named<R>(ranges: R, fold: bool) -> Self
    where
        R: IntoIterator<Item = RangeInclusive<u32>>,
    {
        let mut named = Self::default();
        for range in ranges {
            if fold {
                named.push_folded(*range.start(), *range.end());
            } else {
                named.push(*range.start(), *range.end());
            }
        }
        named.clean();
        named
    }

    /// Adds the members of the clean class `other`, or every code point it
    /// leaves out if `negated` is set.
    pub fn push_class(&mut self, other: &Self, negated: bool) {
        if negated {
            self.extend_negated(&other.ranges);
        } else {
            self.extend(&other.ranges);
        }
    }

    /// Adds a named group, with the case variants of its members if `fold`
    /// is set.
    pub fn push_group(&mut self, group: Group, fold: bool) {
        let ranges = group.ranges.iter();
        let ranges = ranges.map(|&[low, high]| u32::from(low)..=u32::from(high));
        self.push_class(&Self::named(ranges, fold), group.negated);
    }

    /// Sorts the ranges and merges the ones that overlap or touch.
    pub fn clean(&mut self) {
        self.ranges.sort_unstable();
        self.ranges.dedup_by(|range, kept| {
            let merge = range.low <= kept.high.saturating_add(1);
            if merge {
                kept.high = kept.high.max(range.high);
            }
            merge
        });
    }

    /// Replaces a clean class with every code point it leaves out.
    pub fn negate(&mut self) {
        let mut negated = Self::default();
        negated.extend_negated(&self.ranges);
        *self = negated;
    }
}

const DIGIT: &[Chars] = &[['0', '9']];
const SPACE: &[Chars] = &[['\t', '\n'], ['\x0c', '\r'], [' ', ' ']];
const WORD: &[Chars] = &[['0', '9'], ['A', 'Z'], ['_', '_'], ['a', 'z']];

/// A POSIX class and the name that `[[:name:]]` spells it with.
struct Named {
    name: &'static str,
    ranges: &'static [Chars],
}

const fn named(name: &'static str, ranges: &'static [Chars]) -> Named {
    Named { name, ranges }
}

const POSIX: [Named; 14] = [
    named("alnum", &[['0', '9'], ['A', 'Z'], ['a', 'z']]),
    named("alpha", &[['A', 'Z'], ['a', 'z']]),
    named("ascii", &[['\0', '\x7f']]),
    named("blank", &[['\t', '\t'], [' ', ' ']]),
    named("cntrl", &[['\0', '\x1f'], ['\x7f', '\x7f']]),
    named("digit", DIGIT),
    named("graph", &[['!', '~']]),
    named("lower", &[['a', 'z']]),
    named("print", &[[' ', '~']]),
    named("punct", &[['!', '/'], [':', '@'], ['[', '`'], ['{', '~']]),
    named("space", &[['\t', '\r'], [' ', ' ']]),
    named("upper", &[['A', 'Z']]),
    named("word", WORD),
    named("xdigit", &[['0', '9'], ['A', 'F'], ['a', 'f']]),
];

/// The group that the Perl escape `\d`, `\D`, `\s`, `\S`, `\w` or `\W`
/// names, given the letter after the backslash.
pub const fn perl(letter: u8) -> Option<Group> {
    let ranges = match letter.to_ascii_lowercase() {
        b'd' => DIGIT,
        b's' => SPACE,
        b'w' => WORD,
        _ => return None,
    };
    let negated = letter.is_ascii_uppercase();
    Some(Group { negated, ranges })
}

/// The group that a POSIX name such as `alpha` or `^alpha` names: the text
/// between `[:` and `:]`.
pub fn posix(name: &str) -> Option<Group> {
    let (negated, name) = name
        .strip_prefix('^')
        .map_or((false, name), |rest| (true, rest));
    let known = POSIX.iter().find(|known| known.name == name)?;
    let ranges = known.ranges;
    Some(Group { negated, ranges })
}

#[cfg(test)]
mod tests {
    use super::{Class, MAX, Range, perl, posix};

    fn pairs(class: &Class) -> Vec<(u32, u32)> {
        let pair = |range: &Range| (range.low, range.high);
        class.ranges().iter().map(pair).collect()
    }

    #[test]
    fn cleaning_sorts_and_merges() {
        let mut class = Class::default();
        for (low, high) in [(30, 40), (1, 5), (6, 9), (35, 50), (60, 60), (2, 3)] {
            class.push(low, high);
        }
        class.clean();
        assert_eq!(pairs(&class), [(1, 9), (30, 50), (60, 60)], "clean");
        class.negate();
        let negated = [(0, 0), (10, 29), (51, 59), (61, MAX)];
        assert_eq!(pairs(&class), negated, "negate");
    }

    #[test]
    fn folding_adds_every_case_variant() {
        let k = Class::literal(u32::from('k'), true);
        assert_eq!(
            pairs(&k),
            [(0x4b, 0x4b), (0x6b, 0x6b), (0x212a, 0x212a)],
            "k"
        );
        assert_eq!(pairs(&Class::literal(0x6b, false)), [(0x6b, 0x6b)], "exact");
        let mut letters = Class::default();
        letters.push_folded(u32::from('a'), u32::from('z'));
        letters.clean();
        let folded = [(0x41, 0x5a), (0x61, 0x7a), (0x17f, 0x17f), (0x212a, 0x212a)];
        assert_eq!(pairs(&letters), folded, "a-z");
        let mut all = Class::default();
        all.push_folded(0, MAX);
        assert_eq!(pairs(&all), [(0, MAX)], "everything");
        let mut surrogate = Class::default();
        surrogate.push_folded(0xd800, 0xd800);
        assert_eq!(pairs(&surrogate), [(0xd800, 0xd800)], "surrogate");
    }

    #[test]
    fn named_groups_follow_go() {
        let mut class = Class::default();
        class.push_group(perl(b'D').unwrap(), false);
        assert_eq!(pairs(&class), [(0, 0x2f), (0x3a, MAX)], "\\D");
        let mut word = Class::default();
        word.push_group(posix("word").unwrap(), true);
        word.clean();
        let folded = [(0x30, 0x39), (0x41, 0x5a), (0x5f, 0x5f), (0x61, 0x7a)];
        assert_eq!(pairs(&word)[..4], folded, "[:word:] folded");
        assert_eq!(pairs(&word).len(), 6, "with the long s and the Kelvin sign");
        assert!(
            posix("^alpha").is_some_and(|group| group.negated),
            "[:^alpha:]"
        );
        assert!(
            posix("nope").is_none() && perl(b'x').is_none(),
            "unknown names"
        );
    }
}
