//! The tests of the crate: Go's own tables, the patterns of the vendored
//! gopls tests, and a comparison with the real Go on generated fixtures.

mod corpus;
mod find;
mod fixtures;
mod replace;
mod syntax;
mod unicode;

use crate::Regex;
use crate::backtrack::MAX_BITS;
use crate::memory::Memory;

/// The sizes of the backtracker's bit vector that the tests search with:
/// none, so that the Pike VM decides every search; a few words, so that a
/// search passes from one matcher to the other part of the way; and the
/// real size.
const WINDOWS: [usize; 4] = [0, 64, 512, MAX_BITS];

/// `regex` with a backtracker whose bit vector has at most `window` bits.
fn with_window(regex: Regex, window: usize) -> Regex {
    *regex.spare.lock().unwrap() = Memory::with_window(window);
    regex
}

/// `pattern` compiled once for each size in [`WINDOWS`].
fn compile_each(pattern: &str) -> Vec<Regex> {
    let compile = |window: &usize| with_window(Regex::new(pattern).unwrap(), *window);
    WINDOWS.iter().map(compile).collect()
}
