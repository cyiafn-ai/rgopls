//! Reading a `//go:build` line: Go's `Parse`, `IsGoBuild`, `IsPlusBuild`
//! and the expression parser.

use gounicode::{decode_first, is_digit, is_letter, trim_space};

use super::build::Builder;
use super::plus::parse_plus_build_expr;
use super::{Expr, Node, ParseError, SyntaxError};

/// How many `!`-or-operand positions an expression may have. Go limits
/// the size so that nobody can make a tool work hard with one line.
const MAX_SIZE: usize = 1000;

const END: &str = "unexpected end of expression";
const NO_CLOSE: &str = "missing close paren";

/// Parses one line of the form `//go:build ...` or `// +build ...`: Go's
/// `constraint.Parse`.
///
/// # Errors
///
/// Why the line holds no build constraint.
pub fn parse(line: &[u8]) -> Result<Expr, ParseError> {
    if let Some(text) = split_go_build(line) {
        return match parse_expr(text) {
            GoBuild::Whole(expr) => Ok(expr),
            GoBuild::Start(_, error) | GoBuild::Wrong(error) => Err(ParseError::Syntax(error)),
        };
    }
    if let Some(text) = split_plus_build(line) {
        return parse_plus_build_expr(text).map_err(|_complex| ParseError::TooComplex);
    }
    Err(ParseError::NotConstraint)
}

/// The expression that Go's `constraint.Parse` returns for `line`, also
/// where it returns an error beside it.
///
/// For a `//go:build` line whose expression is followed by a token that
/// cannot follow it, as in `//go:build a b`, that is the expression
/// before the token. gofmt goes by the expression and does not look at
/// the error.
#[must_use]
pub fn parse_start(line: &[u8]) -> Option<Expr> {
    let Some(text) = split_go_build(line) else {
        return parse(line).ok();
    };
    match parse_expr(text) {
        GoBuild::Whole(expr) | GoBuild::Start(expr, _) => Some(expr),
        GoBuild::Wrong(_) => None,
    }
}

/// Whether `line` is a `//go:build` line: Go's `constraint.IsGoBuild`.
/// Its expression may still be wrong.
#[must_use]
pub fn is_go_build(line: &[u8]) -> bool {
    split_go_build(line).is_some()
}

/// Whether `line` is a `// +build` line: Go's `constraint.IsPlusBuild`.
#[must_use]
pub fn is_plus_build(line: &[u8]) -> bool {
    split_plus_build(line).is_some()
}

/// `line` without one newline at its end, unless another newline is left.
fn one_line(line: &[u8]) -> Option<&[u8]> {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    (!line.contains(&b'\n')).then_some(line)
}

/// What follows `keyword` at the start of `line`, trimmed. The keyword
/// must end the line or be followed by white space.
fn after_keyword<'line>(line: &'line [u8], keyword: &[u8]) -> Option<&'line [u8]> {
    let rest = line.strip_prefix(keyword)?;
    let trimmed = trim_space(rest);
    (rest.is_empty() || trimmed.len() < rest.len()).then_some(trimmed)
}

/// The expression of a `//go:build` line.
fn split_go_build(line: &[u8]) -> Option<&[u8]> {
    let line = one_line(line)?;
    if !line.starts_with(b"//go:build") {
        return None;
    }
    after_keyword(trim_space(line), b"//go:build")
}

/// The expression of a `// +build` line.
fn split_plus_build(line: &[u8]) -> Option<&[u8]> {
    let line = one_line(line)?;
    let line = trim_space(line.strip_prefix(b"//")?);
    after_keyword(line, b"+build")
}

/// Whether `ch` can be part of a tag.
pub fn is_tag_char(ch: char) -> bool {
    is_letter(ch) || is_digit(ch) || ch == '_' || ch == '.'
}

/// A level of the expression that is still open: the whole expression,
/// or what is in parentheses that are not yet closed.
#[derive(Default)]
struct Level {
    /// Where the `(` is.
    open: usize,
    /// Whether a `!` is in front of the `(`.
    negated: bool,
    /// The operands of `||` read so far, joined.
    alternatives: Option<u32>,
    /// The operands of `&&` read so far, joined.
    factors: Option<u32>,
}

/// What follows an operand.
enum After {
    /// An operator, so another operand is next.
    Operand,
    /// The `)` of the level, which makes the level an operand itself.
    Closed(u32),
    /// The end of the text.
    End,
}

/// The parser of the expression of a `//go:build` line.
///
/// Go's `exprParser` has a method for each rule of the grammar, and they
/// call one another once for each `(`. A line can nest 999 of them, which
/// took most of a 2 MiB stack here, so the open levels are a vector.
/// `operand` is Go's `not` and the start of `atom`. `after` is the rest of
/// `atom` and the loops of `and` and `or`.
struct Parser<'text> {
    text: &'text [u8],
    /// Where the next token starts.
    next: usize,
    /// The last token read. It is empty at the end of the text.
    tok: &'text [u8],
    is_tag: bool,
    /// Where the last token starts.
    pos: usize,
    size: usize,
    levels: Vec<Level>,
    /// Whether the whole expression is read and a token follows it.
    followed: bool,
    out: Builder,
}

/// What Go's `parseExpr` returns for the expression of a `//go:build`
/// line.
enum GoBuild {
    /// The text is an expression.
    Whole(Expr),
    /// The text starts with an expression, and a token that cannot
    /// follow it is next. Go returns both.
    Start(Expr, SyntaxError),
    Wrong(SyntaxError),
}

fn parse_expr(text: &[u8]) -> GoBuild {
    let mut parser = Parser {
        text,
        next: 0,
        tok: b"",
        is_tag: false,
        pos: 0,
        size: 0,
        levels: vec![Level::default()],
        followed: false,
        out: Builder::default(),
    };
    match parser.run() {
        Ok(()) => GoBuild::Whole(parser.out.finish()),
        Err(error) if parser.followed => GoBuild::Start(parser.out.finish(), error),
        Err(error) => GoBuild::Wrong(error),
    }
}

fn error(offset: usize, message: &str) -> SyntaxError {
    let message = message.to_owned();
    SyntaxError { offset, message }
}

impl Parser<'_> {
    fn run(&mut self) -> Result<(), SyntaxError> {
        loop {
            let Some(mut operand) = self.operand()? else {
                continue;
            };
            loop {
                match self.after(operand)? {
                    After::Operand => break,
                    After::Closed(level) => operand = level,
                    After::End => return Ok(()),
                }
            }
        }
    }

    /// Reads a tag, with a `!` in front of it or without, and returns it.
    /// A `(` there opens a level instead, and nothing is returned.
    fn operand(&mut self) -> Result<Option<u32>, SyntaxError> {
        self.size += 1;
        if self.size > MAX_SIZE {
            return Err(error(self.pos, "build expression too large"));
        }
        self.lex()?;
        let negated = self.tok == b"!";
        if negated {
            self.lex()?;
            if self.tok == b"!" {
                return Err(error(self.pos, "double negation not allowed"));
            }
        }
        if self.tok == b"(" {
            self.levels.push(Level {
                open: self.pos,
                negated,
                ..Level::default()
            });
            return Ok(None);
        }
        if !self.is_tag {
            return Err(self.unexpected());
        }
        let name = str::from_utf8(self.tok).unwrap_or_default();
        let tag = self.out.tag(name);
        self.lex()?;
        Ok(Some(self.negate(tag, negated)))
    }

    fn negate(&mut self, x: u32, negated: bool) -> u32 {
        if negated {
            return self.out.push(Node::Not(x));
        }
        x
    }

    /// Joins `operand` to what its level has, and reads on from the token
    /// after it.
    fn after(&mut self, mut operand: u32) -> Result<After, SyntaxError> {
        let Some(level) = self.levels.last_mut() else {
            return Ok(After::End);
        };
        if let Some(factors) = level.factors.take() {
            operand = self.out.push(Node::And(factors, operand));
        }
        if self.tok == b"&&" {
            level.factors = Some(operand);
            return Ok(After::Operand);
        }
        if let Some(alternatives) = level.alternatives.take() {
            operand = self.out.push(Node::Or(alternatives, operand));
        }
        if self.tok == b"||" {
            level.alternatives = Some(operand);
            return Ok(After::Operand);
        }
        let (open, negated) = (level.open, level.negated);
        if self.levels.len() == 1 {
            return self.end();
        }
        if self.tok != b")" {
            return Err(error(open, NO_CLOSE));
        }
        self.lex()?;
        self.levels.pop();
        Ok(After::Closed(self.negate(operand, negated)))
    }

    /// The end of the whole expression, where no token may be left. The
    /// expression is whole by now: its last node is its root.
    fn end(&mut self) -> Result<After, SyntaxError> {
        if self.tok.is_empty() {
            return Ok(After::End);
        }
        self.followed = true;
        Err(self.unexpected())
    }

    /// The error for a token that cannot be where it is.
    fn unexpected(&self) -> SyntaxError {
        if !self.tok.is_empty() {
            let token = str::from_utf8(self.tok).unwrap_or_default();
            return error(self.pos, &format!("unexpected token {token}"));
        }
        // Go reports the end of the text inside parentheses as the
        // parenthesis that is missing, at the place where the text ends.
        let inside = self.levels.len() > 1;
        error(self.pos, if inside { NO_CLOSE } else { END })
    }

    /// Reads the next token.
    fn lex(&mut self) -> Result<(), SyntaxError> {
        self.is_tag = false;
        let rest = self.text.get(self.next..).unwrap_or_default();
        let blank = rest
            .iter()
            .take_while(|&&byte| byte == b' ' || byte == b'\t');
        let start = self.next + blank.count();
        let rest = self.text.get(start..).unwrap_or_default();
        let len = match rest.first() {
            None | Some(b'(' | b')' | b'!') => rest.len().min(1),
            Some(&operator @ (b'&' | b'|')) => {
                if rest.get(1) != Some(&operator) {
                    return Err(invalid(start, char::from(operator)));
                }
                2
            }
            Some(_) => self.tag_len(start, rest)?,
        };
        self.pos = start;
        self.next = start + len;
        self.tok = rest.get(..len).unwrap_or_default();
        Ok(())
    }

    /// The length of the tag that `rest`, the text from `start`, begins
    /// with.
    fn tag_len(&mut self, start: usize, rest: &[u8]) -> Result<usize, SyntaxError> {
        let mut len = 0;
        // A byte that is not UTF-8 decodes as U+FFFD, which is no letter,
        // so a tag is always UTF-8.
        while let Some((ch, size)) = decode_first(rest.get(len..).unwrap_or_default())
            && is_tag_char(ch)
        {
            len += size;
        }
        if len == 0 {
            let first = decode_first(rest).map_or(char::REPLACEMENT_CHARACTER, |(ch, _)| ch);
            return Err(invalid(start, first));
        }
        self.is_tag = true;
        Ok(len)
    }
}

fn invalid(offset: usize, ch: char) -> SyntaxError {
    error(offset, &format!("invalid syntax at {ch}"))
}
