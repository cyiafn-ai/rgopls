//! The directives of a format string as `fmt.Printf` reads one: Go's
//! `golang.org/x/tools/internal/fmtstr`, as far as the highlights of
//! a call need it.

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
