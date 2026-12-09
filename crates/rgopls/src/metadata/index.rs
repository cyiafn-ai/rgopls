//! The packages of a graph by one of their names: a table from a name
//! to places among the packages. A graph has three, and makes them
//! anew whenever a package changes, so a table is one map and two
//! lists however many names it has.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

use gotypes::BuildMix;

/// A number of the table as a place in a list.
fn place(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

/// A count of a list as a number of the table. A graph has fewer
/// packages, files and imports than such a number can count.
fn number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// The places of packages by a name.
#[derive(Clone, Debug)]
pub(super) struct Index<Name> {
    /// The number of each name, from 0 on in the order the names came.
    numbers: HashMap<Name, u32, BuildMix>,
    /// Where the places of each number start in `places`, and behind
    /// the last number where they end.
    starts: Vec<u32>,
    /// The places of all names, those of one name side by side in the
    /// order they came.
    places: Vec<u32>,
}

impl<Name> Default for Index<Name> {
    fn default() -> Self {
        Self {
            numbers: HashMap::default(),
            starts: Vec::new(),
            places: Vec::new(),
        }
    }
}

impl<Name: Borrow<str> + Hash + Eq> Index<Name> {
    /// The places under `name`, which are none for a name the table
    /// does not have.
    pub(super) fn get(&self, name: &str) -> &[u32] {
        let Some(&number) = self.numbers.get(name) else {
            return &[];
        };
        let from = self.starts.get(place(number)).copied().unwrap_or_default();
        let to = self
            .starts
            .get(place(number) + 1)
            .copied()
            .unwrap_or_default();
        self.places.get(place(from)..place(to)).unwrap_or_default()
    }

    /// The names of the table, in no order.
    pub(super) fn names(&self) -> impl Iterator<Item = &Name> {
        self.numbers.keys()
    }
}

/// What is known of one name while its places come in.
#[derive(Clone, Copy)]
struct Tally {
    /// How many places it has.
    count: u32,
    /// The place that came last.
    last: u32,
}

/// A table that is being made: names with places, one pair after the
/// other.
pub(super) struct Pairs<Name> {
    numbers: HashMap<Name, u32, BuildMix>,
    tallies: Vec<Tally>,
    /// The number of a name with a place of it, as they came.
    came: Vec<(u32, u32)>,
}

impl<Name: Borrow<str> + Hash + Eq + Clone> Pairs<Name> {
    /// A table for about `names` names and `pairs` places.
    pub(super) fn new(names: usize, pairs: usize) -> Self {
        Self {
            numbers: HashMap::with_capacity_and_hasher(names, BuildMix::default()),
            tallies: Vec::with_capacity(names),
            came: Vec::with_capacity(pairs),
        }
    }

    /// Whether `name` has a place.
    pub(super) fn has(&self, name: &Name) -> bool {
        self.numbers.contains_key(name.borrow())
    }

    /// Puts the package at `at` under `name`, behind those that are
    /// there, unless it is the one that came last under that name.
    pub(super) fn add(&mut self, name: &Name, at: usize) {
        let at = number(at);
        let known = self.numbers.get(name.borrow()).copied();
        let name = known.unwrap_or_else(|| {
            let new = number(self.tallies.len());
            self.numbers.insert(name.clone(), new);
            self.tallies.push(Tally {
                count: 0,
                last: u32::MAX,
            });
            new
        });
        let Some(tally) = self
            .tallies
            .get_mut(place(name))
            .filter(|tally| tally.last != at)
        else {
            return;
        };
        tally.count += 1;
        tally.last = at;
        self.came.push((name, at));
    }

    /// The table of the pairs.
    pub(super) fn index(self) -> Index<Name> {
        let mut starts = Vec::with_capacity(self.tallies.len() + 1);
        let mut total = 0;
        for tally in &self.tallies {
            starts.push(total);
            total += tally.count;
        }
        starts.push(total);
        // Where the next place of each name goes.
        let mut next = starts.clone();
        let mut places = vec![0; place(total)];
        for (name, at) in self.came {
            let Some(next) = next.get_mut(place(name)) else {
                continue;
            };
            if let Some(slot) = places.get_mut(place(*next)) {
                *slot = at;
            }
            *next += 1;
        }
        Index {
            numbers: self.numbers,
            starts,
            places,
        }
    }
}
