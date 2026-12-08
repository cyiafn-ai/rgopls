//! The Go parser: a port of `go/parser` that turns source bytes into a
//! [`Tree`], node for node, position for position and error for error.
//!
//! [`parse_file`] is Go's `ParseFile` and [`parse_expr`] its
//! `ParseExprFrom`. The parser always goes on after a mistake and always
//! answers with a tree, as Go's does.

mod decls;
mod exprs;
mod generic;
mod loops;
mod params;
mod sets;
mod state;
mod stmts;
mod structs;
mod switches;
#[cfg(test)]
mod tests;
mod types;

use std::ops::BitOr;
use std::thread;

use state::{Budget, Parser, Progress};

use crate::ast::{ExprId, File, MAX_NODES, Pos, Tree};
use crate::scanner::{Error, LineDirective, Parts, adjusted_error};
use crate::token::Token;

/// How many productions may hold one another on the stack of the caller.
/// Deeper source is read again on a thread with a stack made for it.
///
/// The deepest file of Go's own source tree that is not test data needs
/// 29. With [`STACK_PER_LEVEL`] bytes for each, this many take less than
/// a quarter of the 2 MiB stack Rust gives a thread.
const SHALLOW_DEPTH: u32 = 160;

/// What the first attempt of a parse may use.
const SHALLOW: Budget = Budget {
    depth: SHALLOW_DEPTH,
    retry: true,
    nodes: MAX_NODES,
};

/// An upper bound of the stack one such level takes, in bytes: twice what
/// the worst nesting takes in a debug build. The module's `CLAUDE.md` has
/// the measurements.
const STACK_PER_LEVEL: usize = 3072;

/// Stack for what a parse needs besides its nesting.
const STACK_BASE: usize = 1 << 20;

/// What the parser reads and reports: a set of the flags below, joined
/// with `|`. The flags have the values of Go's `parser.Mode`.
///
/// Go's `SkipObjectResolution` is always on, because the parser does not
/// resolve identifiers, and its `Trace` is not ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mode(u8);

impl Mode {
    /// No flag: the whole file, without comments.
    pub const NONE: Self = Self(0);
    /// Stop after the package clause.
    pub const PACKAGE_CLAUSE_ONLY: Self = Self(1);
    /// Stop after the import declarations.
    pub const IMPORTS_ONLY: Self = Self(2);
    /// Keep the comments in the tree.
    pub const PARSE_COMMENTS: Self = Self(4);
    /// Report declaration errors. Without identifier resolution the only
    /// one is a package named `_`.
    pub const DECLARATION_ERRORS: Self = Self(16);
    /// Report every error. Without it the parser drops an error on the
    /// line of the one before, and gives up after more than ten.
    pub const ALL_ERRORS: Self = Self(32);

    /// Whether `flag` is set.
    #[must_use]
    pub const fn has(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }
}

impl BitOr for Mode {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// What a parse gives: the tree, the errors, and the scanner's tables for
/// the positions in both.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    /// The tree. After [`parse_file`] its root is [`Tree::file`].
    pub tree: Tree,
    /// The root after [`parse_expr`]: the expression, unless the parser
    /// gave up.
    pub expr: Option<ExprId>,
    /// The scanner's and the parser's errors, in the order of Go's
    /// `scanner.ErrorList` after its `Sort`.
    pub errors: Vec<Error>,
    /// The offset at which each line starts.
    pub lines: Vec<u32>,
    /// The line directives, in source order.
    pub directives: Vec<LineDirective>,
}

/// What a parse is to read.
#[derive(Clone, Copy)]
enum Goal {
    File,
    Expr,
}

/// What a parse has read: the file, or the expression and no file.
#[derive(Default)]
struct Root {
    file: File,
    expr: Option<ExprId>,
}

/// Parses `src` as a Go source file: Go's `ParseFile`.
///
/// A source that is not Go at all, and one the parser gives up on, give
/// the errors and a file without a name and without declarations.
#[must_use]
pub fn parse_file(src: &[u8], mode: Mode) -> Parsed {
    parse(src, mode, Goal::File)
}

/// Parses `src` as one Go expression, which may be a type: Go's
/// `ParseExprFrom`.
#[must_use]
pub fn parse_expr(src: &[u8], mode: Mode) -> Parsed {
    parse(src, mode, Goal::Expr)
}

/// Parses `src` on the caller's stack if it nests no deeper than fits
/// there, and on a larger stack otherwise.
fn parse(src: &[u8], mode: Mode, goal: Goal) -> Parsed {
    let (parsed, progress) = attempt(src, mode, goal, SHALLOW);
    if progress != Progress::OutOfStack {
        return parsed;
    }
    let deep = Budget {
        depth: u32::MAX,
        ..SHALLOW
    };
    let on_thread = on_large_stack(src.len(), || attempt(src, mode, goal, deep).0);
    on_thread.unwrap_or_else(|| parse_without_thread(src, mode, goal))
}

/// Parses source that nests too deep for the caller's stack where no
/// larger stack is to be had: there such source is too deep, and gets
/// Go's error for that.
fn parse_without_thread(src: &[u8], mode: Mode, goal: Goal) -> Parsed {
    let budget = Budget {
        retry: false,
        ..SHALLOW
    };
    attempt(src, mode, goal, budget).0
}

/// Runs `work` on a thread whose stack holds the deepest nesting that a
/// source of `source_len` bytes can have. A production enters at most
/// three levels before it reads a token, and Go allows
/// [`state::MAX_NESTING`] levels. The answer is `None` if the system has
/// no room for the thread.
fn on_large_stack<W>(source_len: usize, work: W) -> Option<Parsed>
where
    W: FnOnce() -> Parsed + Send,
{
    let most = usize::try_from(state::MAX_NESTING).unwrap_or(usize::MAX);
    let levels = source_len.saturating_mul(3).min(most) + 8;
    let stack = STACK_BASE + levels * STACK_PER_LEVEL;
    thread::scope(|scope| {
        let builder = thread::Builder::new().stack_size(stack);
        let handle = builder.spawn_scoped(scope, work).ok()?;
        handle.join().ok()
    })
}

/// Parses `src` once within `budget`, and says how the parse ended.
fn attempt(src: &[u8], mode: Mode, goal: Goal, budget: Budget) -> (Parsed, Progress) {
    let mut p = Parser::new(src, mode, budget);
    let root = match goal {
        Goal::File => decls::parse_file(&mut p).map(|file| Root { file, expr: None }),
        Goal::Expr => {
            let expr = Some(parse_lone_expr(&mut p));
            let file = File::default();
            Some(Root { file, expr })
        }
    };
    let progress = p.progress;
    (finish(src, p, root), progress)
}

/// Reads an expression that is the whole source.
fn parse_lone_expr(p: &mut Parser<'_>) -> ExprId {
    let x = exprs::parse_rhs(p);
    // The scanner may have put a semicolon at the end.
    if p.at_newline() {
        p.next();
    }
    p.expect(Token::Eof);
    x
}

/// Makes the result of a parse from the parser's state at its end. There
/// is no `root` where the source is likely not Go at all, and the tree is
/// dropped then, as it is when the parser gave up.
fn finish(src: &[u8], p: Parser<'_>, root: Option<Root>) -> Parsed {
    let gave_up = p.progress != Progress::Parsing;
    let Parser {
        scanner,
        source_len,
        tree,
        errors: own,
        ..
    } = p;
    let Parts {
        lines,
        mut errors,
        directives,
    } = scanner.into_parts();
    errors.extend(own);
    if tree.is_full() {
        let message = "file too large: the syntax tree has no room for its nodes".to_owned();
        errors.push(Error { pos: 0, message });
    }
    let kept = root.filter(|_| !gave_up && !tree.is_full());
    let (mut tree, root) =
        kept.map_or_else(|| (Tree::default(), Root::default()), |root| (tree, root));
    let file = File {
        start: Pos::at(0),
        end: Pos::at(source_len),
        ..root.file
    };
    tree.finish(file);
    sort_errors(src, &lines, &directives, &mut errors);
    Parsed {
        tree,
        expr: root.expr,
        errors,
        lines,
        directives,
    }
}

/// Sorts `errors` as Go's `scanner.ErrorList.Sort` does: by the file
/// name, line and column that line directives give, then by message. The
/// scanned file's own name counts as empty, and a directive's name is
/// compared as written. Go leaves the order of errors that are the same
/// in all of that open, and here the offset decides.
fn sort_errors(src: &[u8], lines: &[u32], directives: &[LineDirective], errors: &mut [Error]) {
    errors.sort_by(|one, other| {
        let (left, right) = (
            adjusted_error(src, lines, directives, one),
            adjusted_error(src, lines, directives, other),
        );
        let name = |file: Option<crate::scanner::Span>| file.map_or(&[][..], |span| span.text(src));
        let by_place = name(left.file)
            .cmp(name(right.file))
            .then(left.line.cmp(&right.line))
            .then(left.column.cmp(&right.column));
        let by_message = by_place.then_with(|| one.message.cmp(&other.message));
        by_message.then(one.pos.cmp(&other.pos))
    });
}
