//! The matcher for short searches: a backtracker that never tries the same
//! instruction at the same position twice.
//!
//! A port of Go's `regexp/backtrack.go`. It follows one way through the
//! pattern at a time, in priority order, so the first match it reaches is
//! the one the Pike VM reports, and it carries one set of capture slots
//! where the VM copies a set for every thread. One bit for each pair of
//! instruction and position keeps the time linear; the bits are what
//! limits it to short searches.

use crate::program::{Inst, Op, Program};
use crate::vm::{Point, UNSET, decode};

/// The largest program the backtracker runs, as in Go.
const MAX_INSTS: usize = 500;

/// The most pairs of instruction and position one search may cover, as in
/// Go: 32 KiB of bits.
pub const MAX_BITS: usize = 256 * 1024;

/// The most jobs the stack keeps room for between searches.
const KEPT_JOBS: usize = 4096;

/// How a search ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// With a match, whose slots are in [`Backtracker::matched`].
    Matched,
    /// Without one: there is no match.
    Failed,
    /// Undecided: no match begins before this position, and a match that
    /// begins there would reach past the positions the bits cover.
    Beyond(usize),
}

/// Whether a pair of instruction and position may be tried.
enum Mark {
    /// It has not been tried before.
    New,
    /// It has been tried, and led to no match.
    Seen,
    /// The position is past the ones the bits cover.
    Outside,
}

/// Work to come back to when the current way through the pattern fails.
#[derive(Debug)]
struct Job {
    /// The instruction to go on at, or the capture slot to put back.
    target: u32,
    /// Whether this puts a capture slot back.
    restore: bool,
    /// The position to go on at, or the old value of the slot.
    value: usize,
}

/// The memory of a backtracking search, which a second search reuses.
#[derive(Debug)]
pub struct Backtracker {
    /// The most bits `visited` may hold.
    max_bits: usize,
    jobs: Vec<Job>,
    /// One bit for each pair of instruction and position tried, position
    /// by position from `base`.
    visited: Vec<u64>,
    /// How many words of `visited` the last search wrote to.
    dirty: usize,
    /// The position the search began at.
    base: usize,
    /// How many instructions the program has.
    insts: usize,
    /// The capture slots along the way being followed.
    slots: Vec<usize>,
    /// The capture slots of the match.
    matched: Vec<usize>,
}

impl Default for Backtracker {
    fn default() -> Self {
        Self::new(MAX_BITS)
    }
}

impl Backtracker {
    /// A backtracker that covers at most `max_bits` pairs of instruction
    /// and position in one search.
    pub const fn new(max_bits: usize) -> Self {
        Self {
            max_bits,
            jobs: Vec::new(),
            visited: Vec::new(),
            dirty: 0,
            base: 0,
            insts: 0,
            slots: Vec::new(),
            matched: Vec::new(),
        }
    }

    /// The first `width` capture slots of the match that the last search
    /// ended with.
    pub fn matched(&self) -> &[usize] {
        &self.matched
    }

    /// Searches `haystack` for the leftmost match that starts at or after
    /// `start`, keeping its first `width` capture slots.
    pub fn search(
        &mut self,
        program: &Program,
        haystack: &[u8],
        start: usize,
        width: usize,
    ) -> Outcome {
        if program.insts.len() > MAX_INSTS {
            return Outcome::Beyond(start);
        }
        self.reset(program, haystack, start, width);
        let mut pos = start;
        while let Some(begin) = program.next_start(haystack, pos) {
            if let Some(first) = self.slots.first_mut() {
                *first = begin;
            }
            let outcome = self.attempt(program, haystack, begin);
            let step = decode(haystack, begin).1;
            if outcome != Outcome::Failed || step == 0 {
                return outcome;
            }
            pos = begin + step;
        }
        Outcome::Failed
    }

    /// Forgets the last search and makes room for one of `haystack` from
    /// `start`.
    fn reset(&mut self, program: &Program, haystack: &[u8], start: usize, width: usize) {
        if let Some(dirty) = self.visited.get_mut(..self.dirty) {
            dirty.fill(0);
        }
        self.dirty = 0;
        self.jobs.clear();
        self.jobs.shrink_to(KEPT_JOBS);
        self.slots.clear();
        self.slots.resize(width, UNSET);
        self.matched.clear();
        self.matched.resize(width, UNSET);
        self.base = start;
        self.insts = program.insts.len();
        let positions = haystack.len().saturating_sub(start) + 1;
        let words = (positions * self.insts)
            .div_ceil(64)
            .min(self.max_bits / 64);
        if self.visited.len() < words {
            self.visited.resize(words, 0);
        }
    }

    /// Marks the pair of `pc` and `pos` as tried.
    fn mark(&mut self, pc: u32, pos: usize) -> Mark {
        let pc = usize::try_from(pc).unwrap_or(usize::MAX);
        let bit = (pos - self.base) * self.insts + pc;
        let index = bit / 64;
        let Some(word) = self.visited.get_mut(index) else {
            return Mark::Outside;
        };
        let mask = 1 << (bit % 64);
        if *word & mask != 0 {
            return Mark::Seen;
        }
        *word |= mask;
        self.dirty = self.dirty.max(index + 1);
        Mark::New
    }

    /// Looks for a match that begins at `begin`.
    fn attempt(&mut self, program: &Program, haystack: &[u8], begin: usize) -> Outcome {
        self.jobs.push(Job {
            target: program.start,
            restore: false,
            value: begin,
        });
        while let Some(job) = self.jobs.pop() {
            if job.restore {
                self.set(job.target, job.value);
                continue;
            }
            match self.follow(program, haystack, job.target, job.value) {
                Outcome::Failed => {}
                Outcome::Matched => return Outcome::Matched,
                Outcome::Beyond(_) => return Outcome::Beyond(begin),
            }
        }
        Outcome::Failed
    }

    fn set(&mut self, slot: u32, value: usize) {
        let slot = usize::try_from(slot).unwrap_or(usize::MAX);
        if let Some(place) = self.slots.get_mut(slot) {
            *place = value;
        }
    }

    /// Follows the instructions from `pc` at `pos` until they match or
    /// fail, leaving the other branch of each choice on the stack.
    fn follow(&mut self, program: &Program, haystack: &[u8], pc: u32, pos: usize) -> Outcome {
        let (mut pc, mut pos) = (pc, pos);
        loop {
            match self.mark(pc, pos) {
                Mark::New => {}
                Mark::Seen => return Outcome::Failed,
                Mark::Outside => return Outcome::Beyond(pos),
            }
            let Some(inst) = program.inst(pc) else {
                return Outcome::Failed;
            };
            if inst.op == Op::Match {
                self.set(1, pos);
                self.matched.copy_from_slice(&self.slots);
                return Outcome::Matched;
            }
            let Some(next) = self.step(program, haystack, inst, pos) else {
                return Outcome::Failed;
            };
            pos = next;
            pc = inst.out;
        }
    }

    /// Does what `inst` says at `pos`, and returns the position to go on
    /// at, or `None` if the instruction fails there.
    fn step(
        &mut self,
        program: &Program,
        haystack: &[u8],
        inst: &Inst,
        pos: usize,
    ) -> Option<usize> {
        match inst.op {
            Op::Fail | Op::Match => None,
            Op::Nop => Some(pos),
            Op::Alt => {
                self.jobs.push(Job {
                    target: inst.arg,
                    restore: false,
                    value: pos,
                });
                Some(pos)
            }
            Op::Capture => {
                self.capture(inst.arg, pos);
                Some(pos)
            }
            Op::Assert(assertion) => Point { haystack, pos }.holds(assertion).then_some(pos),
            Op::Char | Op::Set | Op::Any | Op::AnyButNewline => {
                let (code, width) = decode(haystack, pos);
                (width > 0 && program.consumes(inst, code)).then_some(pos + width)
            }
        }
    }

    /// Records `pos` in capture slot `slot`, if the search keeps that
    /// slot, and leaves a job that puts the old value back.
    fn capture(&mut self, slot: u32, pos: usize) {
        let index = usize::try_from(slot).unwrap_or(usize::MAX);
        if let Some(place) = self.slots.get_mut(index) {
            let value = std::mem::replace(place, pos);
            self.jobs.push(Job {
                target: slot,
                restore: true,
                value,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Backtracker, KEPT_JOBS, Outcome};
    use crate::Regex;

    /// How a search of `text` from `start` ends with `bits` bits.
    fn search(pattern: &str, text: &[u8], start: usize, bits: usize) -> (Outcome, Vec<usize>) {
        let regex = Regex::new(pattern).unwrap();
        let mut backtracker = Backtracker::new(bits);
        let outcome = backtracker.search(&regex.program, text, start, regex.program.slots);
        (outcome, backtracker.matched().to_vec())
    }

    #[test]
    fn a_search_the_bits_cover_is_decided() {
        let unset = usize::MAX;
        let found = search("(a+)(b)?c", b"xaac abc", 0, 1024);
        assert_eq!(found, (Outcome::Matched, vec![1, 4, 1, 3, unset, unset]));
        let later = search("(a+)(b)?c", b"xaac abc", 2, 1024);
        assert_eq!(later, (Outcome::Matched, vec![2, 4, 2, 3, unset, unset]));
        let none = search("(a+)(b)?c", b"xaab ab", 0, 1024);
        assert_eq!(none.0, Outcome::Failed);
    }

    #[test]
    fn a_group_on_a_way_that_failed_is_unset_again() {
        let unset = usize::MAX;
        let found = search("(a)b|a(c)", b"ac", 0, 1024);
        assert_eq!(found, (Outcome::Matched, vec![0, 2, unset, unset, 1, 2]));
    }

    #[test]
    fn a_search_past_the_bits_stops_where_no_match_begins_earlier() {
        let mut text = b"abab.abab.abab.".to_vec();
        text.resize(215, b'a');
        text.push(b'c');
        assert_eq!(search("[ab]+c", &text, 0, 512).0, Outcome::Beyond(15));
        assert_eq!(search("[ab]+c", &text, 0, 0).0, Outcome::Beyond(0));
        let whole = search("[ab]+c", &text, 0, 4096);
        assert_eq!(whole, (Outcome::Matched, vec![15, 216]));
    }

    #[test]
    fn a_large_program_is_left_to_the_pike_vm() {
        let text = [b'a'; 600];
        assert_eq!(search("a{500}", &text, 3, 1 << 20).0, Outcome::Beyond(3));
        assert_eq!(search("a{400}", &text, 3, 1 << 20).0, Outcome::Matched);
    }

    #[test]
    fn a_second_search_starts_clean_and_gives_back_a_deep_stack() {
        let regex = Regex::new("(?:a|b)*c").unwrap();
        let mut deep = vec![b'a'; 3 * KEPT_JOBS];
        let mut backtracker = Backtracker::default();
        let mut outcome = |text: &[u8]| backtracker.search(&regex.program, text, 0, 2);
        assert_eq!(outcome(&deep), Outcome::Failed, "no c");
        assert_eq!(outcome(&deep), Outcome::Failed, "no c, again");
        deep.push(b'c');
        assert_eq!(outcome(&deep), Outcome::Matched, "with a c");
        assert_eq!(outcome(b"abc"), Outcome::Matched, "short");
        assert_eq!(backtracker.matched(), [0, 3]);
        assert!(backtracker.jobs.capacity() <= KEPT_JOBS, "stack kept");
    }
}
