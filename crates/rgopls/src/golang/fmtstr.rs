//! The directives of a format string as `fmt.Printf` reads one.
//!
//! Go's `golang.org/x/tools/internal/fmtstr`, as far as highlights and
//! semantic tokens need it, with the format of a call (gopls's
//! `formatStringAndIndex`) and the places of its parts.

use gocheck::FileInfo;
use gosyntax::ast::{BasicLit, CallExpr, Expr, Pos, Tree};
use gosyntax::literal::unquote_first;
use gosyntax::token::Token;
use gotypes::{Store, Type};

/// A part of a format string, as offsets of its bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    /// Where the part starts.
    pub start: usize,
    /// Just after the part.
    pub end: usize,
}

/// A width or a precision that an argument of the call gives: a `*`,
/// with the `[n]` before it and the `.` of a precision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Starred {
    /// The argument of the call that gives the size, counted from 0.
    pub arg: usize,
    /// Where the size is in the format.
    pub span: Span,
}

/// One directive of a format, such as `%[2]*.3d`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operation {
    /// The whole directive in the format.
    pub span: Span,
    /// The verb, and whether it is `%`.
    pub verb: Span,
    /// Whether the verb is `%`, which takes no argument.
    pub percent: bool,
    /// The argument of the call that the verb formats, counted from 0.
    pub arg: usize,
    /// The width, where an argument gives it.
    pub width: Option<Starred>,
    /// The precision, where an argument gives it.
    pub prec: Option<Starred>,
}

/// The reading of one directive: Go's `state`.
struct State<'a> {
    /// The format from the `%` of the directive on.
    text: &'a [u8],
    /// The argument of the call just after the format.
    first_arg: usize,
    /// The argument that is formatted next.
    arg: usize,
    /// Where the last `[n]` starts, and whether nothing used it yet.
    index_at: usize,
    index_pending: bool,
    /// How much of `text` is read.
    read: usize,
    width: Option<Starred>,
    prec: Option<Starred>,
}

impl State<'_> {
    /// The byte that is read next.
    fn peek(&self) -> Option<u8> {
        self.text.get(self.read).copied()
    }

    /// Reads the decimal digits that are next: Go's `scanNum`.
    fn digits(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.read += 1;
        }
    }

    /// Reads an argument index `[n]` if one is next: Go's
    /// `parseIndex`. Nothing when the index is malformed, not
    /// positive or too large for 32 bits.
    fn index(&mut self) -> Option<()> {
        if self.peek() != Some(b'[') {
            return Some(());
        }
        self.index_at = self.read;
        self.read += 1;
        let start = self.read;
        self.digits();
        if self.peek() != Some(b']') {
            return None;
        }
        // No digits are no number.
        let digits = str::from_utf8(self.text.get(start..self.read)?).ok()?;
        let index = digits.parse::<i32>().ok().filter(|&index| index > 0)?;
        self.read += 1;
        self.arg = usize::try_from(index).ok()? + self.first_arg - 1;
        self.index_pending = true;
        Some(())
    }

    /// Reads a width, or a precision after its `.`, if one is next:
    /// Go's `parseSize`. The `.` of a precision is `dot` bytes long.
    fn size(&mut self, dot: usize) -> Option<Starred> {
        if self.peek() != Some(b'*') {
            self.digits();
            return None;
        }
        self.read += 1;
        let start = if self.index_pending {
            self.index_at
        } else {
            self.read - 1
        };
        self.index_pending = false;
        let span = Span {
            start: start - dot,
            end: self.read,
        };
        let starred = Starred {
            arg: self.arg,
            span,
        };
        self.arg += 1;
        Some(starred)
    }

    /// Reads the directive up to its verb: flags, an index, a width,
    /// a precision and one more index.
    fn before_verb(&mut self) -> Option<()> {
        while self.peek().is_some_and(|byte| b"#0+- ".contains(&byte)) {
            self.read += 1;
        }
        self.index()?;
        self.width = self.size(0);
        if self.peek() == Some(b'.') {
            self.read += 1;
            self.index()?;
            self.prec = self.size(1);
        }
        if !self.index_pending {
            self.index()?;
        }
        Some(())
    }
}

/// The directive that `text` starts with, a `%` first, with offsets
/// from that `%`: Go's `parseOperation`. Nothing for a directive
/// that is malformed or has no verb.
fn operation(text: &[u8], first_arg: usize, arg: usize) -> Option<Operation> {
    let mut state = State {
        text,
        first_arg,
        arg,
        index_at: 0,
        index_pending: false,
        read: 1,
        width: None,
        prec: None,
    };
    state.before_verb()?;
    let (verb, length) = gounicode::decode_first(text.get(state.read..)?)?;
    let end = state.read + length;
    let start = if state.index_pending {
        state.index_at
    } else {
        state.read
    };
    Some(Operation {
        span: Span { start: 0, end },
        verb: Span { start, end },
        percent: verb == '%',
        arg: state.arg,
        width: state.width,
        prec: state.prec,
    })
}

impl Span {
    /// The span `by` bytes further on.
    const fn moved(self, by: usize) -> Self {
        Self {
            start: self.start + by,
            end: self.end + by,
        }
    }
}

/// The directives of `format`, which is argument `at` of a call,
/// counted from 0: Go's `Parse`. Nothing when a directive is
/// malformed.
#[must_use]
pub fn parse(format: &[u8], at: usize) -> Option<Vec<Operation>> {
    let first_arg = at + 1;
    let mut arg = first_arg;
    let mut operations = Vec::new();
    let mut i = 0;
    while let Some(rest) = format.get(i..).filter(|rest| !rest.is_empty()) {
        if rest.first() != Some(&b'%') {
            i += 1;
            continue;
        }
        let mut found = operation(rest, first_arg, arg)?;
        let length = found.span.end;
        let moved = |starred: Starred| Starred {
            arg: starred.arg,
            span: starred.span.moved(i),
        };
        found.span = found.span.moved(i);
        found.verb = found.verb.moved(i);
        found.width = found.width.map(moved);
        found.prec = found.prec.map(moved);
        // A `%%` uses no argument, also where a `*` before it took one.
        if !found.percent {
            arg = found.arg + 1;
        }
        operations.push(found);
        i += length;
    }
    Some(operations)
}

/// The length of the UTF-8 encoding of `rune`, as Go's `utf8.RuneLen`
/// gives it for a value of `strconv.UnquoteChar`.
const fn rune_len(rune: u32) -> usize {
    match rune {
        0..=0x7F => 1,
        0x80..=0x7FF => 2,
        0x800..=0xFFFF => 3,
        _ => 4,
    }
}

/// Where byte `target` of the value of the string literal `lit` is in
/// the file, where `raw` is the literal as Go's `BasicLit.Value` has
/// it: Go's `astutil.PosInStringLiteral`.
///
/// Like Go it reads a raw string as if it had escapes: a backslash
/// there with no escape of Go after it ends the walk one byte on.
#[must_use]
pub fn place(lit: BasicLit, raw: &[u8], target: usize) -> Pos {
    let width = lit.end.offset().saturating_sub(lit.pos.offset());
    // A raw string that had carriage returns has lost them.
    let lost = width > raw.len();
    let quote = raw.first().copied().unwrap_or(b'"');
    let mut inner = raw.get(1..raw.len().saturating_sub(1)).unwrap_or_default();
    let (mut at, mut pos) = (0, lit.pos.plus(1));
    while !inner.is_empty() {
        let (rune, length) = unquote_first(inner, quote).unwrap_or((0, inner.len()));
        let line_end = lost && rune == u32::from(b'\n');
        let step = length + usize::from(line_end);
        let next_pos = pos.plus(u32::try_from(step).unwrap_or(u32::MAX));
        let next = at + rune_len(rune);
        if next_pos > lit.end || next > target {
            break;
        }
        inner = inner.get(length..).unwrap_or_default();
        (at, pos) = (next, next_pos);
    }
    pos
}

/// A call with a format: the format as the literal and its value, and
/// where the literal is among the arguments.
#[derive(Clone, Copy, Debug)]
pub struct Formatted {
    /// The call.
    pub call: CallExpr,
    /// The literal.
    pub lit: BasicLit,
    /// Where the literal is among the arguments.
    pub at: usize,
}

/// The format of `call`, when it calls a variadic function and a
/// string literal is its last argument before the variadic ones:
/// gopls's `formatStringAndIndex`.
#[must_use]
pub fn formatted(tree: &Tree, info: &FileInfo, store: &Store, call: CallExpr) -> Option<Formatted> {
    let types = &store.types;
    let typ = info.type_of(call.fun)?.typ;
    let Type::Signature(signature) = types.get(typ) else {
        return None;
    };
    let signature = types.signature(signature);
    let params = types.get(signature.params.filter(|_| signature.variadic)?);
    let Type::Tuple(params) = params else {
        return None;
    };
    let at = params.len().checked_sub(2)?;
    let Expr::BasicLit(lit) = tree.list(call.args).get(at)?.kind() else {
        return None;
    };
    let lit = tree.get(lit);
    (lit.kind == Token::String).then_some(Formatted { call, lit, at })
}
