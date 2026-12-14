//! The character classes that have a name: the Unicode general categories
//! and scripts, with the aliases Go's `regexp` accepts for them.
//!
//! `tables.bin` holds them packed, 21 KiB for 215 tables, because most are
//! asked for rarely or never and each is read from start to end when it is.
//! `tools/gentables` writes the file and documents its format.

use std::ops::RangeInclusive;

/// Every table, one entry after another.
static PACKED: &[u8] = include_bytes!("tables.bin");

/// Takes a varint off the front of `bytes`: seven bits to a byte, lowest
/// first, with the high bit set on every byte but the last.
pub fn varint(bytes: &mut &[u8]) -> Option<u32> {
    let mut value = 0;
    for shift in (0..32).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u32::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

/// Takes `len` bytes off the front of `bytes`.
pub fn take<'b>(bytes: &mut &'b [u8], len: usize) -> Option<&'b [u8]> {
    let (front, rest) = bytes.split_at_checked(len)?;
    *bytes = rest;
    Some(front)
}

/// Whether `name` is the stored name `stored`, as Go's `regexp` compares
/// them: the case of ASCII letters does not count, and neither do spaces,
/// underscores and hyphens.
fn same_name(name: &str, stored: &[u8]) -> bool {
    let kept = name
        .bytes()
        .filter(|byte| !matches!(byte, b' ' | b'_' | b'-'));
    kept.map(|byte| byte.to_ascii_lowercase())
        .eq(stored.iter().copied())
}

/// One table of the file.
struct Entry {
    /// Whether Go adds case variants to it.
    folds: bool,
    /// Its names, each after a byte with its length.
    names: &'static [u8],
    /// Its ranges, packed.
    ranges: &'static [u8],
}

impl Entry {
    /// Takes an entry off the front of `bytes`.
    fn take(bytes: &mut &'static [u8]) -> Option<Self> {
        let folds = take(bytes, 1)?.first().copied()? == 1;
        let count = take(bytes, 1)?.first().copied()?;
        let start = *bytes;
        for _ in 0..count {
            let len = take(bytes, 1)?.first().copied()?;
            take(bytes, usize::from(len))?;
        }
        let names = start.get(..start.len() - bytes.len())?;
        let size = usize::try_from(varint(bytes)?).ok()?;
        let ranges = take(bytes, size)?;
        Some(Self {
            folds,
            names,
            ranges,
        })
    }

    /// The ranges of the table.
    const fn table(&self) -> Table {
        Table {
            folds: self.folds,
            packed: self.ranges,
            next: 0,
        }
    }

    /// The names of the table.
    fn names(&self) -> impl Iterator<Item = &'static [u8]> {
        let mut rest = self.names;
        std::iter::from_fn(move || {
            let len = take(&mut rest, 1)?.first().copied()?;
            take(&mut rest, usize::from(len))
        })
    }
}

/// Every table of the file.
fn entries() -> impl Iterator<Item = Entry> {
    let mut rest = PACKED;
    std::iter::from_fn(move || Entry::take(&mut rest))
}

/// The ranges of code points of a named class, in order, with a gap between
/// each two.
#[derive(Clone, Debug)]
pub struct Table {
    folds: bool,
    packed: &'static [u8],
    /// The code point after the last range read.
    next: u32,
}

impl Table {
    /// Whether Go's `regexp` adds the case variants of the members when a
    /// pattern ignores case. It does so only for the tables Go's `unicode`
    /// package has a folding table for, and for the others the variants
    /// are members already, with one exception: `LC` has no folding table,
    /// so `(?i)\p{LC}` leaves out U+0345, which folds to a cased letter.
    #[must_use]
    pub const fn folds(&self) -> bool {
        self.folds
    }
}

impl Iterator for Table {
    type Item = RangeInclusive<u32>;

    fn next(&mut self) -> Option<Self::Item> {
        let low = self.next + varint(&mut self.packed)?;
        let high = low + varint(&mut self.packed)?;
        self.next = high + 1;
        Some(low..=high)
    }
}

/// The class that Go's `regexp` means by `\p{name}`, or `None` if it knows
/// no such class.
///
/// A name is a general category such as `Lu` or `L`, a script such as
/// `Greek`, an alias of a category such as `Uppercase_Letter`, or `Any`,
/// `ASCII` or `Assigned`. The case of ASCII letters in `name` does not
/// count, and neither do spaces, underscores and hyphens.
#[must_use]
pub fn table(name: &str) -> Option<Table> {
    let named = |entry: &Entry| entry.names().any(|stored| same_name(name, stored));
    entries().find(named).map(|entry| entry.table())
}

#[cfg(test)]
mod tests {
    use super::{Entry, entries, table};
    use crate::{is_digit, is_letter, is_upper};

    /// A table as Go 1.27.0 (Unicode 17.0.0) has it, counted by
    /// `tools/gentables -census`.
    struct Census {
        name: &'static str,
        ranges: usize,
        members: u64,
        /// The sum of the code points of the members.
        sum: u64,
    }

    const fn census(name: &'static str, ranges: usize, members: u64, sum: u64) -> Census {
        Census {
            name,
            ranges,
            members,
            sum,
        }
    }

    const TABLES: [Census; 14] = [
        census("Any", 1, 1_114_112, 620_622_217_216),
        census("Assigned", 735, 299_382, 155_288_405_775),
        census("ASCII", 1, 128, 8128),
        census("C", 741, 954_481, 603_363_512_021),
        census("Cn", 735, 814_730, 465_333_811_441),
        census("L", 684, 145_672, 16_169_005_246),
        census("LC", 144, 4200, 196_723_251),
        census("Lu", 655, 1886, 89_399_941),
        census("Nd", 72, 770, 40_623_335),
        census("Greek", 36, 518, 15_787_342),
        census("Han", 21, 103_351, 13_471_151_684),
        census("Hanifi_Rohingya", 2, 50, 3_444_505),
        census("Old_Turkic", 1, 73, 5_011_012),
        census("Zs", 7, 17, 124_933),
    ];

    #[test]
    fn a_table_has_the_members_go_reports() {
        for want in &TABLES {
            let ranges: Vec<_> = table(want.name).unwrap().collect();
            let members = ranges.iter().flat_map(Clone::clone).map(u64::from);
            let (count, sum) = members.fold((0, 0), |(count, sum), code| (count + 1, sum + code));
            let got = (ranges.len(), count, sum);
            assert_eq!(got, (want.ranges, want.members, want.sum), "{}", want.name);
            let mut pairs = ranges.iter().zip(ranges.iter().skip(1));
            let apart = pairs.all(|(one, next)| one.end() + 1 < *next.start());
            assert!(apart, "gaps in {}", want.name);
        }
    }

    #[test]
    fn the_file_holds_every_table_of_go() {
        // 3 special tables, 38 categories and 174 scripts, with 42 aliases.
        let names: Vec<Vec<&[u8]>> = entries().map(|entry| entry.names().collect()).collect();
        assert_eq!(names.len(), 215, "tables");
        assert_eq!(names.iter().map(Vec::len).sum::<usize>(), 257, "names");
        let ranges = |entry: Entry| entry.table().count();
        assert_eq!(entries().map(ranges).sum::<usize>(), 8356, "ranges");
    }

    #[test]
    fn a_name_is_found_however_it_is_written() {
        let same = |one: &str, other: &str| {
            let (one, other) = (table(one).unwrap(), table(other).unwrap());
            one.eq(other)
        };
        assert!(same("L", "Letter") && same("l", "L"), "an alias and case");
        assert!(
            same("Lu", "Uppercase_Letter"),
            "an alias with an underscore"
        );
        assert!(same("Lu", "uppercase letter") && same("Lu", "UPPERCASE-LETTER"));
        assert!(same("Old_Turkic", "oldturkic") && same("LC", "Cased_Letter"));
        assert!(
            same("Nd", "digit") && same("Cn", "Unassigned"),
            "more aliases"
        );
        assert!(!same("Lu", "Ll"), "different tables differ");
        for name in ["", "_", "Foo", "Lx", "Greek1", "Grëek", "IsGreek", "L&"] {
            assert!(table(name).is_none(), "{name:?} names no table");
        }
    }

    #[test]
    fn go_folds_the_tables_it_has_a_folding_table_for() {
        let folding = [
            "L",
            "Ll",
            "Lt",
            "Lu",
            "M",
            "Mn",
            "Inherited",
            "Common",
            "Greek",
            "ASCII",
        ];
        for name in folding {
            assert!(table(name).unwrap().folds(), "{name}");
        }
        for name in ["LC", "Cased_Letter", "Any", "Assigned", "Nd", "Latin", "Lo"] {
            assert!(!table(name).unwrap().folds(), "{name}");
        }
        assert_eq!(entries().filter(|entry| entry.folds).count(), 10, "tables");
    }

    #[test]
    fn the_tables_agree_with_the_predicates() {
        let names = ["L", "Nd", "Lu"];
        let predicates = [is_letter, is_digit, is_upper];
        for (name, predicate) in names.into_iter().zip(predicates) {
            let mut members = table(name).unwrap().flatten();
            let all = (0..=u32::from(char::MAX)).filter_map(char::from_u32);
            let accepted = all.filter(|&ch| predicate(ch)).map(u32::from);
            assert!(accepted.eq(&mut members), "{name}");
        }
    }
}
