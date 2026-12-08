//! The compiled form of a pattern: a list of instructions for the matcher.
//!
//! The same shape as Go's `regexp/syntax.Prog`, so that the matcher can
//! follow Go's step for step.

use crate::ast::Assertion;
use crate::class::{Class, Range};

/// What one instruction does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// The thread dies.
    Fail,
    /// The thread has matched.
    Match,
    /// Go on at `out`.
    Nop,
    /// Go on at `out`, and at `arg` with lower priority.
    Alt,
    /// Record the position in slot `arg` and go on at `out`.
    Capture,
    /// Go on at `out` if the assertion holds here.
    Assert(Assertion),
    /// Consume the character with code point `arg`.
    Char,
    /// Consume a character of the set numbered `arg`.
    Set,
    /// Consume any character.
    Any,
    /// Consume any character but a newline.
    AnyButNewline,
}

/// One instruction.
#[derive(Clone, Copy, Debug)]
pub struct Inst {
    /// What it does.
    pub op: Op,
    /// The next instruction.
    pub out: u32,
    /// The operand: see [`Op`].
    pub arg: u32,
}

/// A class as the matcher wants it: one bit for each ASCII character, and
/// the sorted ranges for the rest.
#[derive(Clone, Debug)]
pub struct Set {
    ascii: u128,
    ranges: Vec<Range>,
}

impl Set {
    /// The set with the members of a clean class.
    pub fn new(class: &Class) -> Self {
        let mut ascii = 0;
        for range in class.ranges() {
            for code in range.low..=range.high.min(127) {
                ascii |= 1_u128 << code;
            }
        }
        let ranges = class.ranges().to_vec();
        Self { ascii, ranges }
    }

    /// Whether the set holds the character with code point `code`.
    pub fn contains(&self, code: u32) -> bool {
        if code < 128 {
            return (self.ascii >> code) & 1 == 1;
        }
        let ranges = self.ranges.as_slice();
        let after = ranges.partition_point(|range| range.high < code);
        ranges.get(after).is_some_and(|range| range.low <= code)
    }

    /// Whether the set holds a character outside ASCII.
    fn reaches_past_ascii(&self) -> bool {
        self.ranges.last().is_some_and(|range| range.high > 127)
    }
}

/// Where a match can begin, learned from the program, so that the matcher
/// can skip the places where none can.
#[derive(Clone, Debug)]
pub enum Begin {
    /// Anywhere: the pattern can match nothing, or begin with any byte.
    Anywhere,
    /// Only at the start of the haystack.
    AtStart,
    /// Only where the bytes of [`Program::prefix`] are.
    Prefix,
    /// Only at a byte the table holds `true` for.
    Bytes(Box<[bool; 256]>),
}

/// A compiled pattern.
#[derive(Clone, Debug)]
pub struct Program {
    /// The instructions. The first is always [`Op::Fail`].
    pub insts: Vec<Inst>,
    /// The sets that [`Op::Set`] instructions name.
    pub sets: Vec<Set>,
    /// Where matching starts.
    pub start: u32,
    /// How many capture slots the pattern has: two for each group, the
    /// whole match included.
    pub slots: usize,
    /// Where a match can begin.
    pub begin: Begin,
    /// The bytes every match begins with.
    pub prefix: Vec<u8>,
}

/// The first place at or after `from` where `byte` is, found eight bytes at
/// a time.
fn find_byte(haystack: &[u8], from: usize, byte: u8) -> Option<usize> {
    const LOW: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let rest = haystack.get(from..)?;
    let (chunks, tail) = rest.as_chunks::<8>();
    let wanted = LOW * u64::from(byte);
    // A word has a zero byte, which is a match, if the subtraction borrows
    // out of a byte whose own high bit is clear.
    let has = |chunk: &[u8; 8]| {
        let word = u64::from_ne_bytes(*chunk) ^ wanted;
        word.wrapping_sub(LOW) & !word & HIGH != 0
    };
    let skipped = chunks.iter().position(has).unwrap_or(chunks.len()) * 8;
    let near = rest.get(skipped..).unwrap_or(tail);
    let found = near.iter().position(|&candidate| candidate == byte)?;
    Some(from + skipped + found)
}

impl Program {
    /// The instruction at `pc`.
    pub fn inst(&self, pc: u32) -> Option<&Inst> {
        self.insts.get(usize::try_from(pc).ok()?)
    }

    /// Whether the character with code point `code` satisfies the consuming
    /// instruction `inst`.
    pub fn consumes(&self, inst: &Inst, code: u32) -> bool {
        match inst.op {
            Op::Char => inst.arg == code,
            Op::Any => true,
            Op::AnyButNewline => code != u32::from('\n'),
            Op::Set => self.set(inst.arg).is_some_and(|set| set.contains(code)),
            Op::Fail | Op::Match | Op::Nop | Op::Alt | Op::Capture | Op::Assert(_) => false,
        }
    }

    fn set(&self, index: u32) -> Option<&Set> {
        self.sets.get(usize::try_from(index).ok()?)
    }

    /// The first position at or after `pos` where a match can begin, or
    /// `None` if there is none.
    pub fn next_start(&self, haystack: &[u8], pos: usize) -> Option<usize> {
        match &self.begin {
            Begin::Anywhere => Some(pos),
            Begin::AtStart => (pos == 0).then_some(pos),
            Begin::Bytes(table) => {
                let wanted = |byte: &u8| table.get(usize::from(*byte)).is_some_and(|&is| is);
                let skipped = haystack.get(pos..)?.iter().position(wanted)?;
                Some(pos + skipped)
            }
            Begin::Prefix => self.next_prefix(haystack, pos),
        }
    }

    fn next_prefix(&self, haystack: &[u8], pos: usize) -> Option<usize> {
        let first = *self.prefix.first()?;
        let mut from = pos;
        loop {
            from = find_byte(haystack, from, first)?;
            if haystack.get(from..)?.starts_with(&self.prefix) {
                return Some(from);
            }
            from += 1;
        }
    }

    /// The first instruction from `pc` on that is neither a no-op nor a
    /// capture.
    fn skip(&self, pc: u32) -> u32 {
        let mut pc = pc;
        while let Some(inst) = self
            .inst(pc)
            .filter(|inst| matches!(inst.op, Op::Nop | Op::Capture))
        {
            pc = inst.out;
        }
        pc
    }

    /// Fills in `prefix` and `begin` from the instructions.
    pub fn analyse(&mut self) {
        let mut pc = self.skip(self.start);
        let mut utf8 = [0; 4];
        while let Some((ch, out)) = self.literal(pc) {
            self.prefix
                .extend_from_slice(ch.encode_utf8(&mut utf8).as_bytes());
            pc = self.skip(out);
        }
        self.begin = if self.anchored() {
            Begin::AtStart
        } else if self.prefix.is_empty() {
            self.first_bytes().map_or(Begin::Anywhere, Begin::Bytes)
        } else {
            Begin::Prefix
        };
    }

    /// Whether every match must begin at the start of the text: the program
    /// passes `\A` before anything else.
    fn anchored(&self) -> bool {
        let mut pc = self.skip(self.start);
        while let Some(inst) = self.inst(pc) {
            let Op::Assert(assertion) = inst.op else {
                break;
            };
            if assertion == Assertion::BeginText {
                return true;
            }
            pc = self.skip(inst.out);
        }
        false
    }

    /// The one character the instruction at `pc` consumes, if it is that
    /// simple, and the instruction after it. U+FFFD does not count: it
    /// also stands for invalid bytes.
    fn literal(&self, pc: u32) -> Option<(char, u32)> {
        let inst = self.inst(pc).filter(|inst| inst.op == Op::Char)?;
        let ch = char::from_u32(inst.arg).filter(|&ch| ch != char::REPLACEMENT_CHARACTER)?;
        Some((ch, inst.out))
    }

    /// The bytes a match can begin with, or `None` if that is every byte or
    /// the pattern can match nothing at all. Assertions are taken to hold,
    /// which can only add bytes. A character outside ASCII adds every byte
    /// outside ASCII, so that an invalid byte, which reads as U+FFFD, is
    /// never skipped.
    fn first_bytes(&self) -> Option<Box<[bool; 256]>> {
        let mut table = Box::new([false; 256]);
        let mut seen = vec![false; self.insts.len()];
        let mut todo = vec![self.start];
        while let Some(pc) = todo.pop() {
            let index = usize::try_from(pc).ok()?;
            if std::mem::replace(seen.get_mut(index)?, true) {
                continue;
            }
            let inst = self.inst(pc)?;
            match inst.op {
                Op::Match => return None,
                Op::Fail => {}
                Op::Alt => todo.extend([inst.out, inst.arg]),
                Op::Nop | Op::Capture | Op::Assert(_) => todo.push(inst.out),
                Op::Char | Op::Set | Op::Any | Op::AnyButNewline => {
                    self.add_first(inst, &mut table);
                }
            }
        }
        table.contains(&false).then_some(table)
    }

    /// Adds the bytes that the consuming instruction `inst` can begin with.
    fn add_first(&self, inst: &Inst, table: &mut [bool; 256]) {
        let (ascii, high) = table.split_at_mut(128);
        for (code, slot) in (0..).zip(ascii) {
            *slot |= self.consumes(inst, code);
        }
        let past_ascii = match inst.op {
            Op::Char => inst.arg > 127,
            Op::Set => self.set(inst.arg).is_some_and(Set::reaches_past_ascii),
            Op::Any | Op::AnyButNewline => true,
            Op::Fail | Op::Match | Op::Nop | Op::Alt | Op::Capture | Op::Assert(_) => false,
        };
        if past_ascii {
            high.fill(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Set, find_byte};
    use crate::Regex;
    use crate::class::Class;
    use crate::program::Begin;

    #[test]
    fn a_set_holds_the_members_of_its_class() {
        let mut class = Class::default();
        for (low, high) in [(0x30, 0x39), (0x61, 0x7a), (0x7f, 0x90), (0x400, 0x4ff)] {
            class.push(low, high);
        }
        class.clean();
        let set = Set::new(&class);
        for code in [0x30, 0x39, 0x61, 0x7a, 0x7f, 0x80, 0x90, 0x400, 0x4ff] {
            assert!(set.contains(code), "U+{code:04X} is a member");
        }
        for code in [
            0, 0x2f, 0x3a, 0x60, 0x7b, 0x7e, 0x91, 0x3ff, 0x500, 0x10_ffff,
        ] {
            assert!(!set.contains(code), "U+{code:04X} is not a member");
        }
    }

    #[test]
    fn a_byte_is_found_wherever_it_is() {
        let haystack: Vec<u8> = (0..40).collect();
        for byte in 0..40 {
            let at = usize::from(byte);
            assert_eq!(find_byte(&haystack, 0, byte), Some(at), "byte {byte}");
            assert_eq!(
                find_byte(&haystack, at, byte),
                Some(at),
                "byte {byte} from itself"
            );
            assert_eq!(
                find_byte(&haystack, at + 1, byte),
                None,
                "byte {byte} from after"
            );
        }
        assert_eq!(find_byte(&haystack, 0, 0x80), None, "a byte that is absent");
        assert_eq!(find_byte(&haystack, 41, 0), None, "from past the end");
        assert_eq!(
            find_byte(b"\x80\x00\x7f\x81\x01\x80\x80\x80\x01", 0, 1),
            Some(4),
            "borrows"
        );
    }

    /// What the matcher may skip for `pattern`, in a few words.
    fn begin(pattern: &str) -> String {
        let regex = Regex::new(pattern).unwrap();
        match &regex.program.begin {
            Begin::Anywhere => "anywhere".to_owned(),
            Begin::AtStart => "at start".to_owned(),
            Begin::Prefix => format!("prefix {}", regex.program.prefix.escape_ascii()),
            Begin::Bytes(table) => {
                let bytes = (0..=u8::MAX).zip(table.iter()).filter(|(_, is)| **is);
                let bytes: Vec<u8> = bytes.map(|(byte, _)| byte).collect();
                format!("bytes {}", bytes.escape_ascii())
            }
        }
    }

    #[test]
    fn the_start_of_a_match_is_learned_from_the_program() {
        let rows = [
            ("abc", "prefix abc"),
            ("(ab)c+", "prefix abc"),
            ("\\Aabc", "at start"),
            ("^abc", "at start"),
            ("(?m)^abc", "bytes a"),
            ("\\bfoo|bar", "bytes bf"),
            ("[x-z]+1", "bytes xyz"),
            ("(?i)k", "bytes Kk\\x80\\x81"),
            ("a*", "anywhere"),
            ("a|$", "anywhere"),
            (".", "bytes \\x00\\x01"),
            ("(?s).", "anywhere"),
            ("\u{e9}t\u{e9}", "prefix \\xc3\\xa9t\\xc3\\xa9"),
            ("\\x{fffd}", "bytes \\x80\\x81"),
        ];
        for (pattern, want) in rows {
            let got = begin(pattern);
            assert!(got.starts_with(want), "{pattern:?}: {got}");
        }
    }
}
