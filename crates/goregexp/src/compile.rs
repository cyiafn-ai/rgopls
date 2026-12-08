//! Syntax tree to program.
//!
//! A port of Go's `regexp/syntax` `compile.go`, with `simplify.go` folded
//! in: counted repetition is expanded while compiling, and never as a tree.
//! The order of the two branches of every choice is Go's, because that
//! order decides which match wins.

use crate::ast::{Bounds, Node};
use crate::class::{self, Class};
use crate::program::{Begin, Inst, Op, Program, Set};

/// Compiles a tree with `groups` groups, the whole match included.
pub fn compile(node: &Node, groups: usize) -> Program {
    let mut compiler = Compiler {
        program: Program {
            insts: Vec::new(),
            sets: Vec::new(),
            start: 0,
            slots: 2 * groups,
            begin: Begin::Anywhere,
            prefix: Vec::new(),
        },
    };
    compiler.emit(Op::Fail, 0);
    let body = compiler.node(node);
    let matched = compiler.emit(Op::Match, 0);
    compiler.patch(body.holes, matched);
    compiler.program.start = body.start;
    compiler.program.analyse();
    compiler.program
}

/// A list of instruction fields still to be pointed somewhere: the `out`
/// of instruction `n` is hole `2n` and its `arg` is hole `2n + 1`. Each
/// hole holds the next hole of the list until it is patched, and zero ends
/// the list.
#[derive(Clone, Copy, Default)]
struct Holes {
    head: u32,
    tail: u32,
}

impl Holes {
    const fn one(hole: u32) -> Self {
        Self {
            head: hole,
            tail: hole,
        }
    }
}

/// A piece of program under construction.
#[derive(Clone, Copy, Default)]
struct Frag {
    /// The first instruction, or zero for a piece that cannot match.
    start: u32,
    /// The exits.
    holes: Holes,
    /// Whether the piece can match the empty string.
    nullable: bool,
}

/// What a sub-expression is once Go has simplified it, as far as the
/// operator around it cares.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// It matches only the empty string.
    Empty,
    /// It is a `*`, `+` or `?`, told apart by their bounds.
    Loop(Bounds),
    /// Anything else.
    Other,
}

const STAR: (u32, Option<u32>) = (0, None);
const PLUS: (u32, Option<u32>) = (1, None);
const QUEST: (u32, Option<u32>) = (0, Some(1));

struct Compiler {
    program: Program,
}

impl Compiler {
    fn emit(&mut self, op: Op, arg: u32) -> u32 {
        let pc = u32::try_from(self.program.insts.len()).unwrap_or(u32::MAX);
        self.program.insts.push(Inst { op, out: 0, arg });
        pc
    }

    /// An instruction that goes on to whatever follows it.
    fn step(&mut self, op: Op, arg: u32, nullable: bool) -> Frag {
        let start = self.emit(op, arg);
        Frag {
            start,
            holes: Holes::one(start << 1),
            nullable,
        }
    }

    fn slot(&mut self, hole: u32) -> Option<&mut u32> {
        let inst = self
            .program
            .insts
            .get_mut(usize::try_from(hole >> 1).ok()?)?;
        Some(if hole & 1 == 0 {
            &mut inst.out
        } else {
            &mut inst.arg
        })
    }

    /// Points every hole of the list at `target`.
    fn patch(&mut self, holes: Holes, target: u32) {
        let mut hole = holes.head;
        while hole != 0 {
            let Some(slot) = self.slot(hole) else {
                return;
            };
            hole = std::mem::replace(slot, target);
        }
    }

    /// The two lists as one.
    fn join(&mut self, first: Holes, second: Holes) -> Holes {
        if first.head == 0 {
            return second;
        }
        if second.head == 0 {
            return first;
        }
        if let Some(slot) = self.slot(first.tail) {
            *slot = second.head;
        }
        Holes {
            head: first.head,
            tail: second.tail,
        }
    }

    fn node(&mut self, node: &Node) -> Frag {
        match node {
            Node::Empty => self.step(Op::Nop, 0, true),
            Node::Class(class) => self.class(class),
            Node::Assert(assertion) => self.step(Op::Assert(*assertion), 0, true),
            Node::Capture(index, sub) => {
                let open = self.step(Op::Capture, index << 1, true);
                let body = self.node(sub);
                let close = self.step(Op::Capture, (index << 1) | 1, true);
                let opened = self.cat(open, body);
                self.cat(opened, close)
            }
            Node::Repeat(bounds, sub) => self.repeat(*bounds, sub),
            Node::Concat(subs) => {
                let mut subs = subs.iter();
                let first = subs.next().map(|sub| self.node(sub));
                let mut frag = first.unwrap_or_else(|| self.step(Op::Nop, 0, true));
                for sub in subs {
                    let next = self.node(sub);
                    frag = self.cat(frag, next);
                }
                frag
            }
            Node::Alternate(subs) => subs.iter().fold(Frag::default(), |frag, sub| {
                let next = self.node(sub);
                self.alt(frag, next)
            }),
        }
    }

    fn class(&mut self, class: &Class) -> Frag {
        let newline = u32::from('\n');
        let (op, arg) = match class.ranges() {
            [only] if only.low == only.high => (Op::Char, only.low),
            [all] if all.low == 0 && all.high == class::MAX => (Op::Any, 0),
            [before, after]
                if (before.low, before.high) == (0, newline - 1)
                    && (after.low, after.high) == (newline + 1, class::MAX) =>
            {
                (Op::AnyButNewline, 0)
            }
            _ => {
                let index = u32::try_from(self.program.sets.len()).unwrap_or(u32::MAX);
                self.program.sets.push(Set::new(class));
                (Op::Set, index)
            }
        };
        self.step(op, arg, false)
    }

    fn cat(&mut self, first: Frag, second: Frag) -> Frag {
        if first.start == 0 || second.start == 0 {
            return Frag::default();
        }
        self.patch(first.holes, second.start);
        Frag {
            start: first.start,
            holes: second.holes,
            nullable: first.nullable && second.nullable,
        }
    }

    fn alt(&mut self, first: Frag, second: Frag) -> Frag {
        if first.start == 0 {
            return second;
        }
        if second.start == 0 {
            return first;
        }
        let start = self.emit(Op::Alt, second.start);
        if let Some(out) = self.slot(start << 1) {
            *out = first.start;
        }
        Frag {
            start,
            holes: self.join(first.holes, second.holes),
            nullable: first.nullable || second.nullable,
        }
    }

    /// A choice between `body` and what follows, with the preferred one in
    /// `out`. Returns the instruction and the hole that leaves.
    fn choice(&mut self, body: Frag, greedy: bool) -> (u32, Holes) {
        let start = self.emit(Op::Alt, 0);
        let (taken, skipped) = if greedy {
            (start << 1, (start << 1) | 1)
        } else {
            ((start << 1) | 1, start << 1)
        };
        if let Some(slot) = self.slot(taken) {
            *slot = body.start;
        }
        (start, Holes::one(skipped))
    }

    fn quest(&mut self, body: Frag, greedy: bool) -> Frag {
        let (start, skip) = self.choice(body, greedy);
        Frag {
            start,
            holes: self.join(skip, body.holes),
            nullable: true,
        }
    }

    /// The loop of a `*` or `+`: `body`, then the choice to run it again.
    fn cycle(&mut self, body: Frag, greedy: bool) -> Frag {
        let (start, holes) = self.choice(body, greedy);
        self.patch(body.holes, start);
        Frag {
            start,
            holes,
            nullable: true,
        }
    }

    fn plus(&mut self, body: Frag, greedy: bool) -> Frag {
        Frag {
            start: body.start,
            holes: self.cycle(body, greedy).holes,
            nullable: body.nullable,
        }
    }

    fn star(&mut self, body: Frag, greedy: bool) -> Frag {
        if body.nullable {
            // `(x+)?`, so that an empty iteration cannot hide a better
            // match: golang.org/issue/46123.
            let plus = self.plus(body, greedy);
            return self.quest(plus, greedy);
        }
        self.cycle(body, greedy)
    }

    /// `sub` under a `*`, `+` or `?`, with Go's simplifications: a loop of
    /// nothing is nothing, and a loop of the same loop is that loop.
    fn simple(&mut self, bounds: Bounds, sub: &Node) -> Frag {
        let body = self.node(sub);
        match shape(sub) {
            Shape::Empty => body,
            Shape::Loop(inner) if inner == bounds => body,
            Shape::Loop(_) | Shape::Other => match (bounds.min, bounds.max) {
                STAR => self.star(body, bounds.greedy),
                PLUS => self.plus(body, bounds.greedy),
                _ => self.quest(body, bounds.greedy),
            },
        }
    }

    fn repeat(&mut self, bounds: Bounds, sub: &Node) -> Frag {
        let Bounds { min, max, greedy } = bounds;
        let looped = |(min, max)| Bounds { min, max, greedy };
        match (min, max) {
            (0, Some(0)) => self.step(Op::Nop, 0, true),
            STAR | PLUS => self.simple(bounds, sub),
            (1, Some(1)) => self.node(sub),
            (_, None) => {
                let copies = self.copies(sub, min - 1);
                let last = self.simple(looped(PLUS), sub);
                self.cat(copies, last)
            }
            (_, Some(max)) if max > min => {
                let mut optional = self.simple(looped(QUEST), sub);
                for _ in min + 1..max {
                    let copy = self.node(sub);
                    let both = self.cat(copy, optional);
                    optional = self.quest(both, greedy);
                }
                if min == 0 {
                    return optional;
                }
                let copies = self.copies(sub, min);
                self.cat(copies, optional)
            }
            (_, Some(_)) => self.copies(sub, min),
        }
    }

    /// `sub` compiled `count` times in a row, where `count` is not zero.
    fn copies(&mut self, sub: &Node, count: u32) -> Frag {
        let mut frag = self.node(sub);
        for _ in 1..count {
            let next = self.node(sub);
            frag = self.cat(frag, next);
        }
        frag
    }
}

/// What `node` is once Go has simplified it.
fn shape(node: &Node) -> Shape {
    let Node::Repeat(bounds, sub) = node else {
        return if *node == Node::Empty {
            Shape::Empty
        } else {
            Shape::Other
        };
    };
    match (bounds.min, bounds.max) {
        (0, Some(0)) => Shape::Empty,
        (1, Some(1)) => shape(sub),
        STAR | PLUS | QUEST => match shape(sub) {
            Shape::Empty => Shape::Empty,
            Shape::Loop(inner) if inner == *bounds => Shape::Loop(inner),
            Shape::Loop(_) | Shape::Other => Shape::Loop(*bounds),
        },
        (0, Some(_)) => Shape::Loop(Bounds {
            min: 0,
            max: Some(1),
            greedy: bounds.greedy,
        }),
        _ => Shape::Other,
    }
}
