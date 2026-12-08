//! The memory of a search, and the choice of matcher.

use crate::backtrack::{Backtracker, Outcome};
use crate::program::Program;
use crate::vm::Machine;

/// What a search of one program allocates, for the next search to reuse.
#[derive(Debug, Default)]
pub struct Memory {
    backtracker: Backtracker,
    /// The Pike VM, made when a search first needs it.
    machine: Option<Box<Machine>>,
}

impl Memory {
    /// Memory whose backtracker covers at most `max_bits` pairs of
    /// instruction and position, so that a test can make short searches
    /// pass to the Pike VM.
    #[cfg(test)]
    pub const fn with_window(max_bits: usize) -> Self {
        Self {
            backtracker: Backtracker::new(max_bits),
            machine: None,
        }
    }

    /// Searches `haystack` for the leftmost match that starts at or after
    /// `start`, and returns its first `width` capture slots: none to learn
    /// only whether there is a match, two for where it is, and
    /// [`Program::slots`] for every group.
    ///
    /// The backtracker goes first. It decides every search that stays
    /// within the positions it can cover, and the Pike VM takes over from
    /// where it stopped otherwise.
    pub fn search(
        &mut self,
        program: &Program,
        haystack: &[u8],
        start: usize,
        width: usize,
    ) -> Option<&[usize]> {
        let from = match self.backtracker.search(program, haystack, start, width) {
            Outcome::Matched => return Some(self.backtracker.matched()),
            Outcome::Failed => return None,
            Outcome::Beyond(from) => from,
        };
        let machine = self
            .machine
            .get_or_insert_with(|| Box::new(Machine::new(program)));
        machine.search(program, haystack, from, width)
    }
}
