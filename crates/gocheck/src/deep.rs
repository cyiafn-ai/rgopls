//! Deep nesting: a fresh stack for the checker when it has gone down
//! far.
//!
//! The checker calls itself for each level of an expression and for
//! each constant that the one before refers to. Go does the same on a
//! stack that grows up to one gigabyte, and real code needs the depth:
//! a string joined from ten thousand pieces is ten thousand levels,
//! and the parser lets an expression nest a hundred thousand deep.
//! Here every such call goes through [`nested`], which counts
//! the levels and lets a new thread with a stack of its own take over:
//! after the first [`FIRST`] levels, which run on the stack of the
//! caller, and then every [`LEVELS`] levels.
//!
//! A level takes up to 1,300 bytes of stack with optimisation and
//! 2,000 without (a constant that refers to the next), and the text
//! of an expression in an error another 200,000 at most.

use std::panic::resume_unwind;
use std::thread::{Builder, scope};

use crate::built::Unchecked;
use crate::checker::Checker;

/// How many levels run on the stack of the caller: half a megabyte at
/// most.
const FIRST: u32 = 128;

/// How many levels run on the stack of one thread.
const LEVELS: u32 = 2_000;

/// The bytes of the stack of a thread that takes over: twice what its
/// levels take without optimisation.
const STACK: usize = 8 << 20;

/// The level that is not checked any more, the first of thread 126:
/// every expression that the parser accepts fits before it and a
/// chain of constants well past that, on some 300 megabytes of stack.
pub const DEEPEST: u32 = FIRST + 125 * LEVELS;

/// Runs `work`, a step of the check that may lead to itself again,
/// one level further down.
///
/// From [`DEEPEST`] on, or without a thread to go on in, the step
/// is left out and the package is not checked.
pub fn nested<W>(check: &mut Checker<'_>, work: W)
where
    W: FnOnce(&mut Checker<'_>) + Send,
{
    check.depth += 1;
    let past = check.depth.checked_sub(FIRST);
    if !past.is_some_and(|past| past.is_multiple_of(LEVELS)) {
        work(check);
    } else if check.depth >= DEEPEST || !on_fresh_stack(check, work) {
        check.decline(Unchecked::Deep);
    }
    check.depth -= 1;
}

/// Runs `work` in a thread of its own and waits for it. It is
/// false if there is no thread to be had.
fn on_fresh_stack<W>(check: &mut Checker<'_>, work: W) -> bool
where
    W: FnOnce(&mut Checker<'_>) + Send,
{
    scope(|threads| {
        let thread = Builder::new().stack_size(STACK);
        let Ok(running) = thread.spawn_scoped(threads, || work(check)) else {
            return false;
        };
        if let Err(panic) = running.join() {
            resume_unwind(panic);
        }
        true
    })
}
