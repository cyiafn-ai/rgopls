//! The matcher: a Pike VM, which runs every way the pattern could match
//! side by side, one character of input at a time.
//!
//! A port of the NFA of Go's `regexp/exec.go`. Time is linear in the input
//! for every pattern, and the threads are kept in priority order, so the
//! match that wins is the one a backtracking matcher would find first.

use crate::ast::Assertion;
use crate::program::{Inst, Op, Program};

/// The slot value of a group that did not take part in the match.
pub const UNSET: usize = usize::MAX;

/// The code point that stands for the end of the haystack.
const END: u32 = u32::MAX;

/// The character at `pos` and its width in bytes, decoded as Go decodes: an
/// invalid byte is U+FFFD, one byte wide. The width is zero at the end.
pub fn decode(haystack: &[u8], pos: usize) -> (u32, usize) {
    match haystack.get(pos..) {
        None | Some([]) => (END, 0),
        Some([first, ..]) if first.is_ascii() => (u32::from(*first), 1),
        Some(rest) => {
            let decoded = gounicode::decode_first(rest);
            decoded.map_or((END, 0), |(ch, width)| (u32::from(ch), width))
        }
    }
}

/// A position in a haystack.
#[derive(Clone, Copy)]
pub struct Point<'h> {
    /// The haystack.
    pub haystack: &'h [u8],
    /// The offset in it.
    pub pos: usize,
}

impl Point<'_> {
    /// Whether `assertion` holds between the bytes before and after the
    /// position. A byte outside ASCII is neither a newline nor part of a
    /// word, so the bytes decide as well as the characters would.
    pub fn holds(self, assertion: Assertion) -> bool {
        let before = self
            .pos
            .checked_sub(1)
            .and_then(|index| self.haystack.get(index));
        let after = self.haystack.get(self.pos);
        let word = |byte: Option<&u8>| {
            byte.is_some_and(|&byte| byte == b'_' || byte.is_ascii_alphanumeric())
        };
        match assertion {
            Assertion::BeginText => before.is_none(),
            Assertion::BeginLine => before.is_none_or(|&byte| byte == b'\n'),
            Assertion::EndText => after.is_none(),
            Assertion::EndLine => after.is_none_or(|&byte| byte == b'\n'),
            Assertion::WordBoundary => word(before) != word(after),
            Assertion::NotWordBoundary => word(before) == word(after),
        }
    }
}

/// The instructions reached at one position.
#[derive(Debug)]
struct Queue {
    /// Where each instruction sits in `dense`, if it is there. With `dense`
    /// this is a sparse set: clearing it costs nothing.
    sparse: Vec<u32>,
    /// The instructions reached, in the order they were reached.
    dense: Vec<u32>,
    /// The instructions that wait to consume a character or to report a
    /// match, in priority order.
    threads: Vec<u32>,
    /// The capture slots of each thread, one thread after another.
    slots: Vec<usize>,
}

impl Queue {
    fn new(size: usize) -> Self {
        Self {
            sparse: vec![0; size],
            dense: Vec::with_capacity(size),
            threads: Vec::with_capacity(size),
            slots: Vec::new(),
        }
    }

    fn clear(&mut self) {
        self.dense.clear();
        self.threads.clear();
        self.slots.clear();
    }

    /// Adds `pc` and reports whether it was new.
    fn insert(&mut self, pc: u32) -> bool {
        let index = usize::try_from(pc).unwrap_or(usize::MAX);
        let Some(place) = self.sparse.get_mut(index) else {
            return false;
        };
        let at = usize::try_from(*place).unwrap_or(usize::MAX);
        if self.dense.get(at) == Some(&pc) {
            return false;
        }
        *place = u32::try_from(self.dense.len()).unwrap_or(u32::MAX);
        self.dense.push(pc);
        true
    }
}

/// Work left over while following the instructions that consume nothing.
#[derive(Debug)]
enum Job {
    /// Follow the instruction at this address.
    Visit(usize),
    /// Put a capture slot back to what it was before a group was entered.
    Restore(usize, usize),
}

/// Follows the instructions that consume nothing.
#[derive(Debug)]
struct Tracer {
    stack: Vec<Job>,
    /// The capture slots of the thread being followed.
    slots: Vec<usize>,
}

impl Tracer {
    /// Adds to `queue` every instruction that `pc` leads to at `point`
    /// without consuming input, in priority order. The ones that consume a
    /// character or report a match become threads, with a copy of the
    /// capture slots as they are on the way there.
    fn follow(&mut self, program: &Program, queue: &mut Queue, pc: u32, point: Point<'_>) {
        self.visit(program, queue, pc, point);
        while let Some(job) = self.stack.pop() {
            match job {
                Job::Visit(pc) => {
                    let pc = u32::try_from(pc).unwrap_or(0);
                    self.visit(program, queue, pc, point);
                }
                Job::Restore(slot, old) => self.set(slot, old),
            }
        }
    }

    fn set(&mut self, slot: usize, value: usize) {
        if let Some(place) = self.slots.get_mut(slot) {
            *place = value;
        }
    }

    fn visit(&mut self, program: &Program, queue: &mut Queue, pc: u32, point: Point<'_>) {
        let mut pc = pc;
        while queue.insert(pc) {
            let Some(inst) = program.inst(pc) else {
                return;
            };
            match inst.op {
                Op::Nop => {}
                Op::Alt => {
                    let other = usize::try_from(inst.arg).unwrap_or(0);
                    self.stack.push(Job::Visit(other));
                }
                Op::Assert(assertion) if point.holds(assertion) => {}
                Op::Capture => self.capture(inst, point.pos),
                Op::Fail | Op::Assert(_) => return,
                Op::Match | Op::Char | Op::Set | Op::Any | Op::AnyButNewline => {
                    queue.threads.push(pc);
                    queue.slots.extend_from_slice(&self.slots);
                    return;
                }
            }
            pc = inst.out;
        }
    }

    /// Records `pos` in the slot that `inst` names, if the search keeps
    /// that slot, and remembers to put the old value back.
    fn capture(&mut self, inst: &Inst, pos: usize) {
        let slot = usize::try_from(inst.arg).unwrap_or(usize::MAX);
        if let Some(place) = self.slots.get_mut(slot) {
            let old = std::mem::replace(place, pos);
            self.stack.push(Job::Restore(slot, old));
        }
    }
}

/// The memory of a search. One machine serves one program, one search at a
/// time, and a second search reuses what the first allocated.
#[derive(Debug)]
pub struct Machine {
    current: Queue,
    next: Queue,
    tracer: Tracer,
    /// The capture slots of the best match so far.
    matched: Vec<usize>,
}

impl Machine {
    /// A machine for `program`.
    pub fn new(program: &Program) -> Self {
        let size = program.insts.len();
        let stack = Vec::new();
        let slots = Vec::new();
        Self {
            current: Queue::new(size),
            next: Queue::new(size),
            tracer: Tracer { stack, slots },
            matched: Vec::new(),
        }
    }

    /// Searches `haystack` for the leftmost match that starts at or after
    /// `start`, and returns its first `width` capture slots: none to learn
    /// only whether there is a match, two for where it is, and
    /// [`Program::slots`] for every group.
    pub fn search(
        &mut self,
        program: &Program,
        haystack: &[u8],
        start: usize,
        width: usize,
    ) -> Option<&[usize]> {
        self.current.clear();
        self.next.clear();
        self.tracer.slots.resize(width, UNSET);
        self.matched.resize(width, UNSET);
        let mut found = false;
        let mut pos = start;
        loop {
            // With no thread running, skip to where a match can begin.
            let begin = if !self.current.threads.is_empty() {
                Some(pos)
            } else if found {
                None
            } else {
                program.next_start(haystack, pos)
            };
            let Some(begin) = begin else {
                break;
            };
            pos = begin;
            let point = Point { haystack, pos };
            if !found {
                self.seed(program, point);
            }
            let (code, step) = decode(haystack, pos);
            found |= self.step(program, point, code, step);
            if step == 0 || (found && width == 0) {
                break;
            }
            pos += step;
            std::mem::swap(&mut self.current, &mut self.next);
        }
        found.then_some(self.matched.as_slice())
    }

    /// Starts a thread at `point`, behind the ones already running.
    fn seed(&mut self, program: &Program, point: Point<'_>) {
        if let Some((first, rest)) = self.tracer.slots.split_first_mut() {
            *first = point.pos;
            rest.fill(UNSET);
        }
        self.tracer
            .follow(program, &mut self.current, program.start, point);
    }

    /// Runs every waiting thread over the character at `point`, whose code
    /// point is `code` and which is `step` bytes wide, and reports whether
    /// one of them matched. The threads that consume the character wait in
    /// the next queue.
    fn step(&mut self, program: &Program, point: Point<'_>, code: u32, step: usize) -> bool {
        let width = self.matched.len();
        let after = Point {
            haystack: point.haystack,
            pos: point.pos + step,
        };
        let mut found = false;
        let mut slots = self.current.slots.chunks_exact(width.max(1));
        for &pc in &self.current.threads {
            let captured = slots.next().unwrap_or_default();
            let Some(inst) = program.inst(pc) else {
                continue;
            };
            if inst.op == Op::Match {
                // The threads after this one have lower priority.
                self.matched.copy_from_slice(captured);
                found = true;
                break;
            }
            if step > 0 && program.consumes(inst, code) {
                self.tracer.slots.copy_from_slice(captured);
                self.tracer.follow(program, &mut self.next, inst.out, after);
            }
        }
        self.current.clear();
        if let Some(end) = self.matched.get_mut(1).filter(|_| found) {
            *end = point.pos;
        }
        found
    }
}
