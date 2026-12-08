//! Every name of a [`Store`](crate::Store), held once.

use std::hash::{BuildHasherDefault, Hasher};

use gosyntax::token::is_exported;

/// A name: an identifier, an import path or a struct tag. Two names of one
/// [`Names`] are equal when their text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Name(u32);

impl Name {
    /// The name with no text.
    pub const EMPTY: Self = Self(0);
    /// The blank identifier `_`.
    pub const BLANK: Self = Self(1);

    /// The name as a number, for a key.
    #[must_use]
    pub const fn number(self) -> u32 {
        self.0
    }
}

/// What is asked of a name so often that its text is read once for it.
#[derive(Clone, Copy, Debug, Default)]
struct Shape {
    /// Whether the name is exported, as Go's `token.IsExported`.
    exported: bool,
    /// Whether the name has a dot, which no identifier has.
    dotted: bool,
}

/// The names of a store: the text of all of them in one string, and a
/// table that finds a name by its text.
#[derive(Debug)]
pub struct Names {
    /// The text of every name, one after the other.
    text: String,
    /// Where the text of each name ends in `text`.
    ends: Vec<u32>,
    /// The shape of each name.
    shapes: Vec<Shape>,
    /// An open hash table: zero, or the number of a name plus one. Its
    /// length is a power of two.
    slots: Vec<u32>,
}

impl Names {
    /// The names [`Name::EMPTY`] and [`Name::BLANK`].
    #[must_use]
    pub fn new() -> Self {
        let mut names = Self {
            text: String::new(),
            ends: Vec::new(),
            shapes: Vec::new(),
            slots: vec![0; 256],
        };
        for text in ["", "_"] {
            names.intern(text);
        }
        names
    }

    /// The text of `name`. A name of another store has no text.
    #[must_use]
    pub fn get(&self, name: Name) -> &str {
        let index = usize::try_from(name.0).unwrap_or(usize::MAX);
        let end = self.ends.get(index).copied().unwrap_or_default();
        let start = index
            .checked_sub(1)
            .and_then(|before| self.ends.get(before))
            .copied()
            .unwrap_or_default();
        let range =
            usize::try_from(start).unwrap_or_default()..usize::try_from(end).unwrap_or_default();
        self.text.get(range).unwrap_or_default()
    }

    fn shape(&self, name: Name) -> Shape {
        let index = usize::try_from(name.0).unwrap_or(usize::MAX);
        self.shapes.get(index).copied().unwrap_or_default()
    }

    /// Whether `name` is exported, as Go's `token.IsExported`.
    #[must_use]
    pub fn is_exported(&self, name: Name) -> bool {
        self.shape(name).exported
    }

    /// Whether `name` has a dot.
    #[must_use]
    pub fn has_dot(&self, name: Name) -> bool {
        self.shape(name).dotted
    }

    /// The name with this text, if one was made.
    #[must_use]
    pub fn find(&self, text: &str) -> Option<Name> {
        self.slot(text).1
    }

    /// The name with this text. When the names hold four gigabytes of text
    /// or as many names as a number can count, it is [`Name::EMPTY`].
    pub fn intern(&mut self, text: &str) -> Name {
        let (slot, found) = self.slot(text);
        if let Some(name) = found {
            return name;
        }
        let end = u32::try_from(self.text.len() + text.len());
        let number = u32::try_from(self.ends.len());
        let (Ok(end), Ok(number)) = (end, number) else {
            return Name::EMPTY;
        };
        let Some(entry) = number.checked_add(1) else {
            return Name::EMPTY;
        };
        self.text.push_str(text);
        self.ends.push(end);
        self.shapes.push(Shape {
            exported: is_exported(text),
            dotted: text.contains('.'),
        });
        if let Some(place) = self.slots.get_mut(slot) {
            *place = entry;
        }
        if self.ends.len() * 2 > self.slots.len() {
            self.grow();
        }
        Name(number)
    }

    /// How many names there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.ends.len()
    }

    /// Whether there is no name, which is never so.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// The slot of `text` in the table, and the name that is there.
    fn slot(&self, text: &str) -> (usize, Option<Name>) {
        let mask = self.slots.len() - 1;
        let mut at = start(text) & mask;
        // Half of the table is free, so the search ends long before it has
        // seen every slot.
        for _ in 0..=mask {
            let entry = self.slots.get(at).copied().unwrap_or_default();
            let Some(number) = entry.checked_sub(1) else {
                break;
            };
            if self.get(Name(number)) == text {
                return (at, Some(Name(number)));
            }
            at = (at + 1) & mask;
        }
        (at, None)
    }

    /// Doubles the table and puts every name in its new slot.
    fn grow(&mut self) {
        self.slots = vec![0; self.slots.len() * 2];
        for number in 0..u32::try_from(self.ends.len()).unwrap_or(u32::MAX) {
            let (slot, _) = self.slot(self.get(Name(number)));
            if let Some(place) = self.slots.get_mut(slot) {
                *place = number + 1;
            }
        }
    }
}

impl Default for Names {
    fn default() -> Self {
        Self::new()
    }
}

/// Where the search for `text` starts in a table: the lower half of its
/// [`Mix`], which is where the mix of the last word ends up.
#[must_use]
pub fn start(text: &str) -> usize {
    let mut mix = Mix::default();
    mix.write(text.as_bytes());
    usize::try_from(mix.finish() & u64::from(u32::MAX)).unwrap_or_default()
}

/// A hasher for names and for keys that are one or two small numbers.
///
/// It is a multiplication for every eight bytes instead of the keyed hash
/// of the standard library, which a table of ids and identifiers does not
/// need.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for &word in words {
            self.write_u64(u64::from_le_bytes(word));
        }
        if rest.is_empty() {
            return;
        }
        // Four to seven bytes are two words of four that may overlap.
        let halves = rest.first_chunk::<4>().zip(rest.last_chunk::<4>());
        let last = halves.map_or_else(
            || {
                rest.iter()
                    .fold(0, |last, &byte| last << 8 | u64::from(byte))
            },
            |(&low, &high)| {
                u64::from(u32::from_le_bytes(low)) | u64::from(u32::from_le_bytes(high)) << 32
            },
        );
        self.write_u64(last);
    }

    fn write_u32(&mut self, i: u32) {
        self.write_u64(u64::from(i));
    }

    fn write_u64(&mut self, i: u64) {
        // Both halves of the product: its upper half is where the upper
        // bits of the key change the lower bits.
        let (low, high) = (self.0 ^ i).carrying_mul(0x9e37_79b9_7f4a_7c15, 0);
        self.0 = low ^ high;
    }
}

/// Builds a [`Mix`] for a map or a set.
pub type BuildMix = BuildHasherDefault<Mix>;
