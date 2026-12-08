//! The expression of a `//go:build` line.

use std::mem;

use gounicode::{decode_first, is_digit, is_letter};

use super::{Expr, Invalid, Syntax, chain};

/// How many operands an expression may have.
const MAX_SIZE: usize = 1000;

/// Whether `ch` may be part of a tag.
pub fn is_tag_char(ch: char) -> bool {
    is_letter(ch) || is_digit(ch) || ch == '_' || ch == '.'
}

/// How many bytes at the start of `text` are a tag. A byte that is not
/// UTF-8 ends it.
fn tag_len(text: &[u8]) -> usize {
    let mut len = 0;
    while let Some((ch, size)) = decode_first(text.get(len..).unwrap_or_default())
        && is_tag_char(ch)
    {
        len += size;
    }
    len
}

/// The part of an expression that is being read: the whole of it, or
/// what is between a `(` and its `)`.
struct Group {
    /// Where the `(` is.
    open: usize,
    /// Whether a `!` is before the `(`.
    negated: bool,
    /// The operands of the `||` chain that are complete.
    or: Option<Expr>,
    /// The operands of the `&&` chain that is being read.
    and: Option<Expr>,
}

/// `x`, or `!x`.
fn negate(x: Expr, negated: bool) -> Expr {
    if negated { Expr::Not(Box::new(x)) } else { x }
}

/// A parser with one token of lookahead.
///
/// Go's parser is four functions that call each other, one level for
/// each parenthesis. This one keeps the open parentheses in a list, so
/// that a line of a thousand of them needs no deeper stack than any
/// other. It reads the same tokens in the same order and finds the same
/// mistakes at the same places.
struct Parser<'a> {
    text: &'a [u8],
    /// Where the next token is read.
    at: usize,
    /// The last token read, empty at the end of the text.
    token: &'a [u8],
    is_tag: bool,
    /// Where the last token starts.
    start: usize,
    /// How many operands were started.
    size: usize,
    /// What is being read.
    group: Group,
    /// What was being read before each open parenthesis, outermost first.
    open: Vec<Group>,
}

impl Parser<'_> {
    /// A mistake at the last token read.
    fn fault(&self, what: Syntax) -> Invalid {
        let near = match what {
            Syntax::UnexpectedToken => String::from_utf8_lossy(self.token).into(),
            Syntax::UnexpectedEnd
            | Syntax::TooLarge
            | Syntax::DoubleNegation
            | Syntax::MissingParen
            | Syntax::InvalidCharacter => "".into(),
        };
        Invalid::Syntax {
            offset: self.start,
            what,
            near,
        }
    }

    /// The character at the start of `rest`, where the next token would
    /// be read, starts none.
    fn invalid_character(&self, rest: &[u8]) -> Invalid {
        let ch = decode_first(rest).map_or(char::REPLACEMENT_CHARACTER, |(ch, _)| ch);
        let (offset, what) = (self.at, Syntax::InvalidCharacter);
        Invalid::Syntax {
            offset,
            what,
            near: ch.to_string().into(),
        }
    }

    /// Reads an expression to its end, or to a `)` that closes nothing.
    fn expression(&mut self) -> Result<Expr, Invalid> {
        loop {
            let negated = self.operand()?;
            if self.token == b"(" {
                let inner = Group {
                    open: self.start,
                    negated,
                    or: None,
                    and: None,
                };
                self.open.push(mem::replace(&mut self.group, inner));
                continue;
            }
            let x = negate(self.tag()?, negated);
            if let Some(whole) = self.complete(x)? {
                return Ok(whole);
            }
        }
    }

    /// Adds the operand `x` to what is being read. It ends every chain
    /// that no operator continues, and every group that such a chain
    /// ends. When that is all of them, the answer is the expression.
    fn complete(&mut self, mut x: Expr) -> Result<Option<Expr>, Invalid> {
        loop {
            x = chain(self.group.and.take(), x, Expr::And);
            if self.token == b"&&" {
                self.group.and = Some(x);
                return Ok(None);
            }
            x = chain(self.group.or.take(), x, Expr::Or);
            if self.token == b"||" {
                self.group.or = Some(x);
                return Ok(None);
            }
            let Some(outer) = self.open.pop() else {
                return Ok(Some(x));
            };
            if self.token != b")" {
                self.start = self.group.open;
                return Err(self.fault(Syntax::MissingParen));
            }
            self.lex()?;
            x = negate(x, self.group.negated);
            self.group = outer;
        }
    }

    /// Reads the start of an operand: the token after an operator, and
    /// the one after that if the first is a `!`, which is the answer.
    fn operand(&mut self) -> Result<bool, Invalid> {
        self.size += 1;
        if self.size > MAX_SIZE {
            return Err(self.fault(Syntax::TooLarge));
        }
        self.lex()?;
        if self.token != b"!" {
            return Ok(false);
        }
        self.lex()?;
        if self.token == b"!" {
            return Err(self.fault(Syntax::DoubleNegation));
        }
        Ok(true)
    }

    /// The tag that the last token is, with the token after it read.
    fn tag(&mut self) -> Result<Expr, Invalid> {
        if self.token.is_empty() {
            // An expression that ends inside parentheses lacks the
            // closing one, and Go says so where it ends.
            let inside = !self.open.is_empty();
            let what = if inside {
                Syntax::MissingParen
            } else {
                Syntax::UnexpectedEnd
            };
            return Err(self.fault(what));
        }
        if !self.is_tag {
            return Err(self.fault(Syntax::UnexpectedToken));
        }
        let tag = String::from_utf8_lossy(self.token).into();
        self.lex()?;
        Ok(Expr::Tag(tag))
    }

    /// Reads the next token.
    fn lex(&mut self) -> Result<(), Invalid> {
        self.is_tag = false;
        let rest = self.text.get(self.at..).unwrap_or_default();
        let blank = rest
            .iter()
            .take_while(|&&byte| byte == b' ' || byte == b'\t')
            .count();
        let rest = rest.get(blank..).unwrap_or_default();
        self.at += blank;
        let len = match rest.first() {
            None => 0,
            Some(b'(' | b')' | b'!') => 1,
            Some(&byte @ (b'&' | b'|')) => {
                if rest.get(1) != Some(&byte) {
                    return Err(self.invalid_character(rest));
                }
                2
            }
            Some(_) => {
                let len = tag_len(rest);
                if len == 0 {
                    return Err(self.invalid_character(rest));
                }
                self.is_tag = true;
                len
            }
        };
        self.token = rest.get(..len).unwrap_or_default();
        self.start = self.at;
        self.at += len;
        Ok(())
    }
}

/// Parses the expression `text` of a `//go:build` line.
pub fn parse(text: &[u8]) -> Result<Expr, Invalid> {
    let group = Group {
        open: 0,
        negated: false,
        or: None,
        and: None,
    };
    let (token, open) = (&b""[..], Vec::new());
    let mut parser = Parser {
        text,
        at: 0,
        token,
        is_tag: false,
        start: 0,
        size: 0,
        group,
        open,
    };
    let x = parser.expression()?;
    if parser.token.is_empty() {
        return Ok(x);
    }
    Err(parser.fault(Syntax::UnexpectedToken))
}
