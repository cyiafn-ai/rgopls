//! Regular expressions with the syntax and the matching rules of Go's
//! `regexp` package.
//!
//! gopls matches text with Go's `regexp`, and its tests locate text and
//! check messages with it, so a drop-in replacement needs an engine that
//! accepts the same patterns and reports the same matches. A pattern is
//! parsed to a syntax tree, compiled to a small program and run by a Pike
//! VM, as in Go: matching takes time linear in the input for every pattern.
//!
//! The haystack is bytes. Like Go, the engine reads it as UTF-8 and treats
//! each byte that is not part of a valid encoding as U+FFFD.
//!
//! One part of Go's syntax is missing: the Unicode classes `\p{...}` and
//! `\P{...}`. A pattern that uses one does not compile.

mod ast;
mod class;
mod compile;
mod fault;
mod parse;
mod program;
mod template;
#[cfg(test)]
mod tests;
mod vm;

pub use fault::{Code, SyntaxError};

use std::sync::Mutex;

use program::Program;
use vm::Machine;

/// Where a match or a group is in the haystack, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// The offset of the first byte.
    pub start: usize,
    /// The offset after the last byte.
    pub end: usize,
}

/// A match and its groups. Group 0 is the whole match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Captures {
    slots: Vec<usize>,
}

impl Captures {
    /// How many groups there are, the whole match included.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.slots.len() / 2
    }

    /// Whether there are no groups. Never true: group 0 is always there.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Where group `group` matched, or `None` if it took no part in the
    /// match or does not exist.
    #[must_use]
    pub fn get(&self, group: usize) -> Option<Span> {
        span(&self.slots, group)
    }
}

fn span(slots: &[usize], group: usize) -> Option<Span> {
    template::group(slots, group).map(|(start, end)| Span { start, end })
}

/// A compiled pattern.
#[derive(Debug)]
pub struct Regex {
    pattern: Box<str>,
    program: Program,
    /// The name of each group by number, empty for a group without one.
    names: Vec<String>,
    /// The memory of the last search, for the next one to reuse.
    spare: Mutex<Option<Machine>>,
}

impl Clone for Regex {
    fn clone(&self) -> Self {
        Self {
            pattern: self.pattern.clone(),
            program: self.program.clone(),
            names: self.names.clone(),
            spare: Mutex::new(None),
        }
    }
}

impl Regex {
    /// Compiles `pattern`, as `regexp.Compile` does.
    ///
    /// # Errors
    ///
    /// Returns the syntax error Go reports for a pattern it rejects, and
    /// [`Code::UnsupportedUnicodeClass`] for a `\p` or `\P` class.
    pub fn new(pattern: &str) -> Result<Self, SyntaxError> {
        let parse::Parsed { node, names } = parse::parse(pattern)?;
        let program = compile::compile(&node, names.len());
        let pattern = pattern.into();
        let spare = Mutex::new(None);
        Ok(Self {
            pattern,
            program,
            names,
            spare,
        })
    }

    /// A machine to search with: the spare one if no other thread has it,
    /// and a new one otherwise. Hand it back with [`Regex::keep`].
    fn machine(&self) -> Machine {
        let spare = self
            .spare
            .try_lock()
            .ok()
            .and_then(|mut spare| spare.take());
        spare.unwrap_or_else(|| Machine::new(&self.program))
    }

    /// Keeps `machine` for the next search.
    fn keep(&self, machine: Machine) {
        if let Ok(mut spare) = self.spare.try_lock() {
            *spare = Some(machine);
        }
    }

    /// The pattern as it was written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.pattern
    }

    /// How many capturing groups the pattern has, not counting the whole
    /// match: Go's `NumSubexp`.
    #[must_use]
    pub const fn capture_count(&self) -> usize {
        self.names.len().saturating_sub(1)
    }

    /// The name of each group by number, as Go's `SubexpNames` lists them:
    /// the first is the whole match, and a group without a name has the
    /// empty name.
    #[must_use]
    pub fn capture_names(&self) -> &[String] {
        &self.names
    }

    /// Whether the pattern matches anywhere in `haystack`.
    #[must_use]
    pub fn is_match(&self, haystack: &[u8]) -> bool {
        let mut machine = self.machine();
        let found = machine.search(&self.program, haystack, 0, 0).is_some();
        self.keep(machine);
        found
    }

    /// The leftmost match in `haystack`.
    #[must_use]
    pub fn find(&self, haystack: &[u8]) -> Option<Span> {
        self.find_at(haystack, 0)
    }

    /// The leftmost match that starts at or after `start`. The pattern
    /// still sees the bytes before `start`: `^` does not match there, and
    /// `\b` looks at the byte before it.
    #[must_use]
    pub fn find_at(&self, haystack: &[u8], start: usize) -> Option<Span> {
        let mut machine = self.machine();
        let slots = machine.search(&self.program, haystack, start, 2);
        let found = slots.and_then(|slots| span(slots, 0));
        self.keep(machine);
        found
    }

    /// The leftmost match in `haystack`, with its groups.
    #[must_use]
    pub fn captures(&self, haystack: &[u8]) -> Option<Captures> {
        self.captures_at(haystack, 0)
    }

    /// The leftmost match that starts at or after `start`, with its
    /// groups. See [`Regex::find_at`].
    #[must_use]
    pub fn captures_at(&self, haystack: &[u8], start: usize) -> Option<Captures> {
        let mut machine = self.machine();
        let slots = machine.search(&self.program, haystack, start, self.program.slots);
        let found = slots.map(|slots| Captures {
            slots: slots.to_vec(),
        });
        self.keep(machine);
        found
    }

    /// Every match in `haystack` from left to right, none overlapping
    /// another: Go's `FindAllIndex`. An empty match directly after another
    /// match is left out.
    #[must_use]
    pub fn find_all(&self, haystack: &[u8]) -> Vec<Span> {
        let mut spans = Vec::new();
        self.each_match(haystack, 2, |slots| spans.extend(span(slots, 0)));
        spans
    }

    /// Every match in `haystack` with its groups: Go's
    /// `FindAllSubmatchIndex`. See [`Regex::find_all`].
    #[must_use]
    pub fn captures_all(&self, haystack: &[u8]) -> Vec<Captures> {
        let mut all = Vec::new();
        self.each_match(haystack, self.program.slots, |slots| {
            let slots = slots.to_vec();
            all.push(Captures { slots });
        });
        all
    }

    /// Calls `visit` with the first `width` capture slots of each match
    /// that Go's `FindAll` family reports.
    fn each_match(&self, haystack: &[u8], width: usize, mut visit: impl FnMut(&[usize])) {
        let mut machine = self.machine();
        let mut pos = 0;
        let mut previous_end = None;
        while let Some(slots) = machine.search(&self.program, haystack, pos, width) {
            let found = span(slots, 0).unwrap_or(Span {
                start: pos,
                end: pos,
            });
            // An empty match directly after another match does not count,
            // and the search moves on by one character.
            let empty = found.end == pos;
            if !empty || previous_end != Some(found.start) {
                visit(slots);
            }
            previous_end = Some(found.end);
            pos = found.end + usize::from(empty) * vm::decode(haystack, pos).1.max(1);
            if pos > haystack.len() {
                break;
            }
        }
        self.keep(machine);
    }

    /// `haystack` with every match replaced by `template`, in which `$1`
    /// or `${1}` stands for the text of group 1, `$name` or `${name}` for
    /// the text of the group with that name, and `$$` for a dollar sign:
    /// Go's `ReplaceAllString`.
    #[must_use]
    pub fn replace_all(&self, haystack: &str, template: &str) -> String {
        let width = if template.contains('$') {
            self.program.slots
        } else {
            2
        };
        let bytes = haystack.as_bytes();
        let mut out = String::with_capacity(haystack.len());
        let mut copied = 0;
        let mut pos = 0;
        let mut machine = self.machine();
        while let Some(slots) = machine.search(&self.program, bytes, pos, width) {
            let found = span(slots, 0).unwrap_or(Span {
                start: pos,
                end: pos,
            });
            out.push_str(haystack.get(copied..found.start).unwrap_or_default());
            // An empty match directly after another match is not replaced.
            if found.end > copied || found.start == 0 {
                template::expand(&mut out, template, haystack, slots, &self.names);
            }
            copied = found.end;
            pos = found.end.max(pos + vm::decode(bytes, pos).1.max(1));
            if pos > bytes.len() {
                break;
            }
        }
        self.keep(machine);
        out.push_str(haystack.get(copied..).unwrap_or_default());
        out
    }
}

/// `text` with a backslash before every character that means something in
/// a pattern, so that the result matches `text` and nothing else: Go's
/// `regexp.QuoteMeta`.
#[must_use]
pub fn quote_meta(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len());
    for ch in text.chars() {
        if r"\.+*?()|[]{}^$".contains(ch) {
            quoted.push('\\');
        }
        quoted.push(ch);
    }
    quoted
}
