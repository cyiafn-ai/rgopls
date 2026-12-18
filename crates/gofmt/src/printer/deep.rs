//! Trees that nest deep: how much stack the printer may take, and where
//! it gets more.
//!
//! The printer calls itself for each level of the tree, as Go's does. A
//! goroutine's stack grows as needed. A thread's does not, and running
//! out of it ends the process. So each expression and each statement
//! first asks whether the stack has room for it.

use std::error::Error;
use std::{fmt, mem, ptr, thread};

use gosyntax::ast::{CommentGroup, DeclId, ExprId, Id, Node, StmtId, Tree, TypeSpec, children};

use super::{Root, Source, attempt};
use crate::Config;

/// How much stack a tree of the usual depth may take on the stack of
/// the caller: an eighth of the 2 MiB that Rust gives a thread. The
/// `CLAUDE.md` beside this file says how much real files take.
const SHALLOW_STACK: usize = 256 << 10;

/// An upper bound of the stack that one level of a tree takes, in bytes:
/// three times what the worst nesting takes in a debug build. The
/// `CLAUDE.md` beside this file has the measurements.
const STACK_PER_LEVEL: usize = 8 << 10;

/// Stack for what printing needs besides the levels of the tree. Half of
/// it stays free as a margin.
const STACK_BASE: usize = 1 << 20;

/// A tree that nests deeper than the stack has room for, where the
/// system gives no thread with a larger stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooDeep;

impl fmt::Display for TooDeep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the syntax tree nests too deep to print")
    }
}

impl Error for TooDeep {}

/// How much stack the printer may take, measured from where it started.
#[derive(Clone, Copy, Debug)]
pub struct Stack {
    /// The address of a local variable of the function that started.
    base: usize,
    /// How far from `base` a local variable may be.
    budget: usize,
    /// Whether a node was left out for lack of stack. The output is
    /// wrong then, and the file is printed again with more.
    spent: bool,
}

impl Stack {
    /// No limit: for a printer that takes the limit of another.
    pub const UNLIMITED: Self = Self {
        base: 0,
        budget: usize::MAX,
        spent: false,
    };

    /// A stack that may grow by `budget` bytes from where the caller is.
    pub fn here(budget: usize) -> Self {
        let local = 0_u8;
        Self {
            base: ptr::from_ref(&local).addr(),
            budget,
            spent: false,
        }
    }

    /// Whether the stack has no room for another level of the tree. The
    /// node that asks is left out then, and so is every node after it.
    pub fn is_spent(&mut self) -> bool {
        let local = 0_u8;
        let used = self.base.abs_diff(ptr::from_ref(&local).addr());
        self.spent |= used > self.budget;
        self.spent
    }

    /// Takes over what a printer inside this one found: it shares the
    /// stack.
    pub const fn join(&mut self, inner: Self) {
        self.spent |= inner.spent;
    }
}

/// How many nodes hold one another in `tree` at most.
fn depth(tree: &Tree) -> usize {
    let mut depth = 0;
    // The nodes of one level, and those that they hold.
    let mut level = vec![Node::File];
    let mut held = Vec::new();
    while !level.is_empty() {
        depth += 1;
        for &node in &level {
            children(tree, node, &mut held);
        }
        level.clear();
        mem::swap(&mut level, &mut held);
    }
    depth
}

/// Go's `Config.Fprint` for an `*ast.File`: the file of `source` as Go
/// source text.
///
/// # Errors
///
/// [`TooDeep`] when the tree nests deeper than the caller's stack has
/// room for and the system gives no thread with a larger one.
pub fn print_file(config: Config, source: Source<'_>) -> Result<Vec<u8>, TooDeep> {
    print(config, source, Root::File(None))
}

/// Go's `Config.Fprint` for an `ast.Expr`: the expression `x` of the
/// file of `source` as Go source text. The comments of the file are
/// left out, as Go leaves them out for a node that is no file.
///
/// # Errors
///
/// [`TooDeep`], as [`print_file`].
pub fn print_expr(config: Config, source: Source<'_>, x: ExprId) -> Result<Vec<u8>, TooDeep> {
    print(config, source, Root::Expr(x))
}

/// Go's `Config.Fprint` for a `printer.CommentedNode` of an
/// `ast.Expr`: the expression `x` with those of the comment groups
/// `groups`, some of the file's in source order, that the expression
/// spans.
///
/// # Errors
///
/// [`TooDeep`], as [`print_file`].
pub fn print_commented(
    config: Config,
    source: Source<'_>,
    x: ExprId,
    groups: &[CommentGroup],
) -> Result<Vec<u8>, TooDeep> {
    print(config, source, Root::Commented(x, groups))
}

/// Go's `Config.Fprint` for an `ast.Expr` and an empty file set.
///
/// That is [`print_expr`] where no node has a line, so that what
/// spans lines in the source is joined. gopls prints the types of
/// results so.
///
/// # Errors
///
/// [`TooDeep`], as [`print_file`].
pub fn print_bare(config: Config, source: Source<'_>, x: ExprId) -> Result<Vec<u8>, TooDeep> {
    print(config, source, Root::Bare(x))
}

/// Go's `Config.Fprint` for an `ast.Decl` whose `Doc` is nil.
///
/// That is the declaration `d` of the file of `source` without its
/// doc comment, as gopls prints one for the hover of a built-in. The
/// comments of the file are left out, as for [`print_expr`], and those
/// of the specs and fields inside are printed.
///
/// # Errors
///
/// [`TooDeep`], as [`print_file`].
pub fn print_decl(config: Config, source: Source<'_>, d: DeclId) -> Result<Vec<u8>, TooDeep> {
    print(config, source, Root::Decl(d))
}

/// Go's `Config.Fprint` for an `*ast.TypeSpec` whose `Doc` and
/// `Comment` are nil.
///
/// That is the type spec `s` of the file of `source` alone, as gopls
/// prints one for the hover of a type. The comments of the file are
/// left out, as for [`print_expr`], and those of the fields inside are
/// printed.
///
/// # Errors
///
/// [`TooDeep`], as [`print_file`].
pub fn print_type_spec(
    config: Config,
    source: Source<'_>,
    s: Id<TypeSpec>,
) -> Result<Vec<u8>, TooDeep> {
    print(config, source, Root::TypeSpec(s))
}

/// Go's `Config.Fprint` for an `ast.Stmt`.
///
/// That is the statement `s` of the file of `source` alone, as gopls
/// prints a statement it makes. The comments of the file are left out,
/// as for [`print_expr`].
///
/// # Errors
///
/// [`TooDeep`], as [`print_file`].
pub fn print_stmt(config: Config, source: Source<'_>, s: StmtId) -> Result<Vec<u8>, TooDeep> {
    print(config, source, Root::Stmt(s))
}

/// What Go's `Config.Fprint` writes for `root`.
///
/// A tree of the usual depth is printed on the caller's stack. One that
/// is deeper is printed again on a thread whose stack is sized for it.
pub fn print<'src>(
    config: Config,
    source: Source<'src>,
    root: Root<'src>,
) -> Result<Vec<u8>, TooDeep> {
    if let Some(out) = attempt(config, source, root, Stack::here(SHALLOW_STACK)) {
        return Ok(out);
    }
    let size = STACK_BASE + depth(source.tree) * STACK_PER_LEVEL;
    let deep = || attempt(config, source, root, Stack::here(size - STACK_BASE / 2));
    let printed = thread::scope(|scope| {
        let builder = thread::Builder::new().stack_size(size);
        let handle = builder.spawn_scoped(scope, deep).ok()?;
        handle.join().ok()?
    });
    printed.ok_or(TooDeep)
}
