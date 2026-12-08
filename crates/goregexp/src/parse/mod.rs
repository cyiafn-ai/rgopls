//! Pattern text to syntax tree.
//!
//! A port of the parser of Go's `regexp/syntax` in the mode `regexp.Compile`
//! uses: Perl syntax, where `^` and `$` match at the ends of the text until
//! `(?m)` says otherwise and a negated class matches a newline.

mod cursor;
mod group;
mod repeat;
mod set;
mod tree;

use crate::ast::{Assertion, Node};
use crate::class::{self, Class};
use crate::fault::{Code, SyntaxError};
use cursor::Cursor;
use tree::{MAX_HEIGHT, MAX_RANGES, MAX_SIZE, Tree};

/// A parsed pattern.
pub struct Parsed {
    /// The syntax tree.
    pub node: Node,
    /// The name of each group, by group number. Group 0, the whole match,
    /// and a group without a name have the empty name.
    pub names: Vec<String>,
}

/// Parses `pattern`.
pub fn parse(pattern: &str) -> Result<Parsed, SyntaxError> {
    let mut parser = Parser {
        cursor: Cursor { pattern, pos: 0 },
        flags: Flags(0),
        outer: Vec::new(),
        frame: Frame::new(None, Flags(0)),
        names: vec![String::new()],
        last_repeat: None,
        ranges: 0,
    };
    while let Some(byte) = parser.cursor.peek() {
        let start = parser.cursor.pos;
        let repeated = parser.step(byte)?;
        parser.last_repeat = repeated.then_some(start);
    }
    parser.finish()
}

/// The switches that `(?imsU)` sets.
#[derive(Clone, Copy)]
struct Flags(u8);

impl Flags {
    /// `i`: letters match either case.
    const FOLD: u8 = 1;
    /// `m`: `^` and `$` match at line ends too.
    const MULTI_LINE: u8 = 2;
    /// `s`: `.` matches a newline.
    const DOT_NEWLINE: u8 = 4;
    /// `U`: repetition prefers fewer, and `?` after it prefers more.
    const LAZY: u8 = 8;

    const fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }
}

/// A group that is still open, or the pattern as a whole.
struct Frame {
    /// The alternatives that a `|` has ended.
    branches: Vec<Tree>,
    /// The pieces of the alternative being read.
    pieces: Vec<Tree>,
    /// The group's number, if it captures.
    capture: Option<u32>,
    /// The flags to restore when the group closes.
    flags: Flags,
}

impl Frame {
    const fn new(capture: Option<u32>, flags: Flags) -> Self {
        Self {
            branches: Vec::new(),
            pieces: Vec::new(),
            capture,
            flags,
        }
    }
}

struct Parser<'p> {
    cursor: Cursor<'p>,
    flags: Flags,
    /// The groups around `frame`, innermost last.
    outer: Vec<Frame>,
    /// The innermost open group.
    frame: Frame,
    names: Vec<String>,
    /// Where the repetition operator that ends at the cursor began, if one
    /// does. Go rejects a second operator directly after it.
    last_repeat: Option<usize>,
    /// How many ranges the classes read so far have, all together.
    ranges: usize,
}

impl Parser<'_> {
    /// Adds a piece to the alternative being read, unless the tree it
    /// completes is deeper or larger than Go allows.
    fn push(&mut self, tree: Tree) -> Result<(), SyntaxError> {
        let tree = self.checked(tree)?;
        self.frame.pieces.push(tree);
        Ok(())
    }

    fn checked(&self, tree: Tree) -> Result<Tree, SyntaxError> {
        if tree.size > MAX_SIZE {
            return Err(SyntaxError::new(Code::Large, self.cursor.pattern));
        }
        if tree.height > MAX_HEIGHT {
            return Err(SyntaxError::new(Code::NestingDepth, self.cursor.pattern));
        }
        Ok(tree)
    }

    fn push_leaf(&mut self, node: Node) {
        self.frame.pieces.push(Tree::leaf(node));
    }

    /// Adds a class, unless the classes of the pattern then have more
    /// ranges than Go allows.
    fn push_class(&mut self, class: Class) -> Result<(), SyntaxError> {
        self.ranges = self.ranges.saturating_add(class.ranges().len());
        if self.ranges > MAX_RANGES {
            return Err(SyntaxError::new(Code::Large, self.cursor.pattern));
        }
        self.push_leaf(Node::Class(class));
        Ok(())
    }

    fn push_literal(&mut self, code: u32) {
        let fold = self.flags.has(Flags::FOLD);
        self.push_leaf(Node::Class(Class::literal(code, fold)));
    }

    /// Reads the construct that starts with `byte` and reports whether it
    /// was a repetition operator.
    fn step(&mut self, byte: u8) -> Result<bool, SyntaxError> {
        match byte {
            b'*' | b'+' | b'?' => repeat::operator(self, byte)?,
            b'{' => return repeat::braces(self),
            b'(' => group::open(self)?,
            b')' => group::close(self)?,
            b'[' => {
                let class = set::bracketed(&mut self.cursor, self.flags.has(Flags::FOLD))?;
                self.push_class(class)?;
            }
            b'\\' => self.backslash()?,
            b'|' | b'^' | b'$' | b'.' => self.punctuation(byte)?,
            _ => {
                let literal = self.cursor.bump().map_or(0, u32::from);
                self.push_literal(literal);
            }
        }
        Ok(matches!(byte, b'*' | b'+' | b'?'))
    }

    /// Reads a backslash and what it escapes, outside a bracketed class.
    fn backslash(&mut self) -> Result<(), SyntaxError> {
        let start = self.cursor.pos;
        let assertion = match self.cursor.rest().as_bytes().get(1) {
            Some(b'A') => Assertion::BeginText,
            Some(b'z') => Assertion::EndText,
            Some(b'b') => Assertion::WordBoundary,
            Some(b'B') => Assertion::NotWordBoundary,
            Some(b'Q') => {
                self.quoted();
                return Ok(());
            }
            Some(b'C') => {
                self.cursor.pos += 2;
                return Err(self.cursor.fail(Code::InvalidEscape, start));
            }
            _ => return self.escaped(),
        };
        self.cursor.pos += 2;
        self.push_leaf(Node::Assert(assertion));
        Ok(())
    }

    /// Reads `\Q...\E`: the text between is literal. A missing `\E` quotes
    /// the rest of the pattern.
    fn quoted(&mut self) {
        self.cursor.pos += 2;
        let rest = self.cursor.rest();
        let (literal, after) = rest.split_once("\\E").unwrap_or((rest, ""));
        for ch in literal.chars() {
            self.push_literal(u32::from(ch));
        }
        self.cursor.pos = self.cursor.pattern.len() - after.len();
    }

    /// Reads an escape that names a class, such as `\d`, or one character.
    fn escaped(&mut self) -> Result<(), SyntaxError> {
        let mut class = Class::default();
        if set::escaped(&mut self.cursor, &mut class, self.flags.has(Flags::FOLD))? {
            class.clean();
            self.push_class(class)?;
        } else {
            let code = self.cursor.escape()?;
            self.push_literal(code);
        }
        Ok(())
    }

    fn punctuation(&mut self, byte: u8) -> Result<(), SyntaxError> {
        self.cursor.pos += 1;
        let multi_line = self.flags.has(Flags::MULTI_LINE);
        let node = match byte {
            b'|' => return self.bar(),
            b'^' if multi_line => Node::Assert(Assertion::BeginLine),
            b'^' => Node::Assert(Assertion::BeginText),
            b'$' if multi_line => Node::Assert(Assertion::EndLine),
            b'$' => Node::Assert(Assertion::EndText),
            _ if self.flags.has(Flags::DOT_NEWLINE) => Node::Class(Class::of(0, class::MAX)),
            _ => {
                let mut dot = Class::of(u32::from('\n'), u32::from('\n'));
                dot.negate();
                Node::Class(dot)
            }
        };
        self.push_leaf(node);
        Ok(())
    }

    /// Ends the alternative being read at a `|`.
    fn bar(&mut self) -> Result<(), SyntaxError> {
        let pieces = std::mem::take(&mut self.frame.pieces);
        let branch = self.checked(Tree::concat(pieces))?;
        self.frame.branches.push(branch);
        Ok(())
    }

    /// Turns a finished frame into one tree.
    fn collapse(&self, frame: Frame) -> Result<Tree, SyntaxError> {
        let Frame {
            mut branches,
            pieces,
            ..
        } = frame;
        branches.push(self.checked(Tree::concat(pieces))?);
        self.checked(Tree::alternate(branches))
    }

    fn finish(mut self) -> Result<Parsed, SyntaxError> {
        if !self.outer.is_empty() {
            return Err(SyntaxError::new(Code::MissingParen, self.cursor.pattern));
        }
        let frame = std::mem::replace(&mut self.frame, Frame::new(None, self.flags));
        let Tree { node, .. } = self.collapse(frame)?;
        let names = self.names;
        Ok(Parsed { node, names })
    }
}
