//! Go's `go/build/constraint`: the build constraint of a `//go:build` or
//! `// +build` line.
//!
//! [`parse()`] reads a line, [`Expr`] is the expression it holds, and
//! [`Expr::plus_build_lines`] writes an expression back as `// +build`
//! lines. gofmt keeps the two forms in step with these, so the Go printer
//! needs them to answer as Go does for every line.

mod build;
mod lines;
mod parse;
mod plus;
#[cfg(test)]
mod tests;

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use build::Builder;
pub use parse::{is_go_build, is_plus_build, parse, parse_start};

/// A piece of the text of an expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    start: u32,
    len: u32,
}

/// One node of an expression. A child is named by its index, and is
/// always before its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Node {
    Tag(Span),
    Not(u32),
    And(u32, u32),
    Or(u32, u32),
}

/// A build constraint: tags joined by `!`, `&&` and `||`. It is Go's
/// `constraint.Expr`.
///
/// The printed form is the canonical one that gofmt writes after
/// `//go:build`.
///
/// gofmt joins the expressions of all `// +build` lines of a file, and a
/// file can have any number of them. So the nodes are in one vector, the
/// root last, and nothing here calls itself once for each level of an
/// expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    /// The names of the tags, one after the other.
    text: String,
    nodes: Vec<Node>,
}

/// Which children of a node are written in parentheses.
#[derive(Clone, Copy)]
enum Wrap {
    Nothing,
    /// The operands of `&&`.
    Or,
    /// The operands of `||`.
    And,
    /// The operand of `!`.
    AndOr,
}

/// What is left to write of an expression.
enum Piece {
    Node(u32, Wrap),
    Text(&'static str),
}

/// The values a constraint can be worked out in: what its three
/// operators do to them.
pub trait Truth: Copy + Default {
    /// `!self`.
    #[must_use]
    fn not(self) -> Self;
    /// `self && other`.
    #[must_use]
    fn and(self, other: Self) -> Self;
    /// `self || other`.
    #[must_use]
    fn or(self, other: Self) -> Self;
}

impl Truth for bool {
    fn not(self) -> Self {
        !self
    }

    fn and(self, other: Self) -> Self {
        self && other
    }

    fn or(self, other: Self) -> Self {
        self || other
    }
}

impl Expr {
    /// `self && other`, as Go's `&AndExpr{X: self, Y: other}`.
    #[must_use]
    pub fn and(self, other: &Self) -> Self {
        let mut builder = Builder::from(self);
        let left = builder.root();
        let right = builder.graft(other);
        builder.push(Node::And(left, right));
        builder.finish()
    }

    /// Whether the constraint holds when `ok` says which tags are set:
    /// Go's `Expr.Eval`. `ok` is asked about every tag, from left to
    /// right, whatever the answers are.
    pub fn eval<F>(&self, ok: F) -> bool
    where
        F: FnMut(&str) -> bool,
    {
        self.eval_as(ok)
    }

    /// What the constraint comes to when `of` gives each tag a value
    /// of a logic `T`: the walk a Go program makes over the nodes of
    /// an expression when two values are not enough for it. `of` is
    /// asked about every tag, from left to right.
    pub fn eval_as<T, F>(&self, mut of: F) -> T
    where
        T: Truth,
        F: FnMut(&str) -> T,
    {
        let mut values: Vec<T> = Vec::with_capacity(self.nodes.len());
        let value = |values: &[T], id: u32| at(values, id).unwrap_or_default();
        for &node in &self.nodes {
            let holds = match node {
                Node::Tag(span) => of(self.tag(span)),
                Node::Not(x) => value(&values, x).not(),
                Node::And(x, y) => value(&values, x).and(value(&values, y)),
                Node::Or(x, y) => value(&values, x).or(value(&values, y)),
            };
            values.push(holds);
        }
        values.last().copied().unwrap_or_default()
    }

    /// The least Go version the constraint implies, such as `go1.18`, or
    /// nothing if it implies none: Go's `constraint.GoVersion`.
    #[must_use]
    pub fn go_version(&self) -> String {
        lines::go_version(self)
    }

    /// The `// +build` lines that mean what the expression means: Go's
    /// `constraint.PlusBuildLines`.
    ///
    /// # Errors
    ///
    /// [`TooComplex`] for an expression that the lines cannot say, which
    /// is one with `||` inside `&&` inside `||` inside `&&`.
    pub fn plus_build_lines(&self) -> Result<Vec<String>, TooComplex> {
        lines::plus_build_lines(self)
    }

    fn tag(&self, span: Span) -> &str {
        let start = usize::try_from(span.start).unwrap_or(usize::MAX);
        let end = start.saturating_add(usize::try_from(span.len).unwrap_or(usize::MAX));
        self.text.get(start..end).unwrap_or_default()
    }

    fn root(&self) -> u32 {
        index(self.nodes.len().saturating_sub(1))
    }

    fn node(&self, id: u32) -> Node {
        let nothing = Span { start: 0, len: 0 };
        at(&self.nodes, id).unwrap_or(Node::Tag(nothing))
    }
}

/// `list[id]`.
fn at<T: Copy>(list: &[T], id: u32) -> Option<T> {
    list.get(usize::try_from(id).ok()?).copied()
}

/// `at` as the index of a node. An expression never has more nodes than
/// an index can name: its text would be more than four gigabytes long.
fn index(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// The expression as gofmt writes it after `//go:build`: Go's
/// `Expr.String`.
impl Display for Expr {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let mut todo = vec![Piece::Node(self.root(), Wrap::Nothing)];
        while let Some(piece) = todo.pop() {
            let (id, wrap) = match piece {
                Piece::Text(text) => {
                    f.write_str(text)?;
                    continue;
                }
                Piece::Node(id, wrap) => (id, wrap),
            };
            let (x, y, operator, operands, wrapped) = match self.node(id) {
                Node::Tag(span) => {
                    f.write_str(self.tag(span))?;
                    continue;
                }
                Node::Not(x) => {
                    f.write_str("!")?;
                    todo.push(Piece::Node(x, Wrap::AndOr));
                    continue;
                }
                Node::And(x, y) => (
                    x,
                    y,
                    " && ",
                    Wrap::Or,
                    matches!(wrap, Wrap::And | Wrap::AndOr),
                ),
                Node::Or(x, y) => (
                    x,
                    y,
                    " || ",
                    Wrap::And,
                    matches!(wrap, Wrap::Or | Wrap::AndOr),
                ),
            };
            if wrapped {
                f.write_str("(")?;
                todo.push(Piece::Text(")"));
            }
            todo.push(Piece::Node(y, operands));
            todo.push(Piece::Text(operator));
            todo.push(Piece::Node(x, operands));
        }
        Ok(())
    }
}

/// Why a line is no build constraint: the errors of Go's
/// `constraint.Parse`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// The line is neither a `//go:build` nor a `// +build` line.
    NotConstraint,
    /// The expression of a `//go:build` line is not well formed.
    Syntax(SyntaxError),
    /// A `// +build` line has more than 100 operators.
    TooComplex,
}

impl Display for ParseError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConstraint => f.write_str("not a build constraint"),
            Self::Syntax(error) => error.fmt(f),
            Self::TooComplex => TooComplex.fmt(f),
        }
    }
}

impl Error for ParseError {}

/// A mistake in the expression of a `//go:build` line: Go's
/// `constraint.SyntaxError`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    /// The byte offset of the mistake in the expression, which starts
    /// after `//go:build` and the white space that follows it.
    pub offset: usize,
    /// What is wrong, in Go's words.
    pub message: String,
}

impl Display for SyntaxError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for SyntaxError {}

/// An expression that `// +build` lines cannot say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooComplex;

impl Display for TooComplex {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("expression too complex for // +build lines")
    }
}

impl Error for TooComplex {}
