//! The value of a string constant, which may be a concatenation that is
//! not carried out yet: Go's `stringVal`.
//!
//! `"a" + "b" + "c" + …` makes one value for each `+`. Joining the
//! bytes at each would copy the first string once per `+`, so a
//! concatenation keeps its two sides and joins them when it is read
//! (golang.org/issue/23348).

use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A string of bytes, or the two strings it is the concatenation of.
#[derive(Debug)]
enum State {
    Whole(Arc<[u8]>),
    Sum(Arc<Text>, Arc<Text>),
}

/// The value of a string constant.
#[derive(Debug)]
pub struct Text {
    /// The length in bytes, which a concatenation knows without joining.
    length: usize,
    state: Mutex<State>,
}

/// The state behind the lock. A thread that panicked while it held the
/// lock left a state that is whole either way.
fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The length up to which two strings are joined byte by byte into
/// one allocation. A longer one is copied in blocks, into a buffer
/// first.
const SHORT: usize = 256;

/// The bytes of `left` followed by `right`, `length` in all, each of
/// which may be a concatenation in turn.
fn joined(length: usize, left: &Arc<Text>, right: &Arc<Text>) -> Arc<[u8]> {
    // The sides wait on a stack, the left one on top: a chain of a
    // hundred thousand `+` is as deep, and recursion would not come
    // back from it.
    let mut waiting = vec![Arc::clone(right), Arc::clone(left)];
    let mut joined = Vec::with_capacity(length);
    while let Some(part) = waiting.pop() {
        match &*lock(&part.state) {
            State::Whole(bytes) => joined.extend_from_slice(bytes),
            State::Sum(left, right) => {
                waiting.push(Arc::clone(right));
                waiting.push(Arc::clone(left));
            }
        }
    }
    joined.into()
}

impl Text {
    /// The string of `bytes`.
    pub fn new(bytes: &[u8]) -> Self {
        Self {
            length: bytes.len(),
            state: Mutex::new(State::Whole(bytes.into())),
        }
    }

    /// `left` followed by `right`, which are not joined yet.
    pub fn sum(left: &Arc<Self>, right: &Arc<Self>) -> Self {
        Self {
            length: left.length.saturating_add(right.length),
            state: Mutex::new(State::Sum(Arc::clone(left), Arc::clone(right))),
        }
    }

    /// The length in bytes.
    pub const fn length(&self) -> usize {
        self.length
    }

    /// The bytes. A concatenation is joined here, once, and lets go of
    /// its two sides.
    pub fn bytes(&self) -> Arc<[u8]> {
        let mut state = lock(&self.state);
        let whole = match &*state {
            State::Whole(bytes) => return Arc::clone(bytes),
            State::Sum(left, right) => match (left.whole(), right.whole()) {
                (Some(left), Some(right)) if self.length <= SHORT => {
                    // Two short strings, as in most programs: the
                    // bytes go straight into their one allocation.
                    left.iter().chain(right.iter()).copied().collect()
                }
                _ => joined(self.length, left, right),
            },
        };
        *state = State::Whole(Arc::clone(&whole));
        whole
    }

    /// The bytes, where the string is not a concatenation.
    fn whole(&self) -> Option<Arc<[u8]>> {
        match &*lock(&self.state) {
            State::Whole(bytes) => Some(Arc::clone(bytes)),
            State::Sum(..) => None,
        }
    }

    /// Moves the two sides of a concatenation to `waiting`.
    fn release(&mut self, waiting: &mut Vec<Arc<Self>>) {
        let state = self.state.get_mut().unwrap_or_else(PoisonError::into_inner);
        if matches!(state, State::Sum(..))
            && let State::Sum(left, right) = mem::replace(state, State::Whole(Arc::default()))
        {
            waiting.push(left);
            waiting.push(right);
        }
    }
}

impl Drop for Text {
    /// Lets go of a chain of concatenations link by link. Left to
    /// itself, each link would drop the next from inside its own drop,
    /// as deep as the chain is long.
    fn drop(&mut self) {
        let mut waiting = Vec::new();
        self.release(&mut waiting);
        while let Some(part) = waiting.pop() {
            if let Some(mut text) = Arc::into_inner(part) {
                text.release(&mut waiting);
            }
        }
    }
}
