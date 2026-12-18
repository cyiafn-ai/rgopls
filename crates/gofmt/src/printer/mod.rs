//! Go's `go/printer`: a syntax tree written as Go source.
//!
//! The printer walks the tree and writes tokens, white space and the
//! comments of the file between them into one buffer. Literals and
//! comments are in [`tabwriter::ESCAPE`] bytes. The buffer then goes
//! through the tab writer, which lines up the cells of consecutive lines,
//! and through the trimmer, which drops the escapes and the white space
//! at the end of lines.

mod binary;
mod calls;
mod comments;
mod control;
mod decls;
mod deep;
mod doc;
mod exprs;
mod fields;
mod gobuild;
mod items;
mod lists;
mod numbers;
mod output;
mod params;
mod prefix;
mod size;
mod space;
mod stmts;
mod strip;
#[cfg(test)]
mod tests;
mod trim;

use std::collections::HashMap;

use gosyntax::ast::{
    Comment, CommentGroup, DeclId, ExprId, Id, Node, Pos, Stmt, StmtId, Tree, TypeSpec,
};
use gosyntax::scanner::line_column;
use gosyntax::token::Token;

use deep::Stack;
pub use deep::{
    TooDeep, print, print_bare, print_commented, print_decl, print_expr, print_file, print_stmt,
    print_type_spec,
};
use space::Pending;
use tabwriter::{Flags, Layout, Sink as _, Writer};
use trim::Trimmer;

use crate::imports::Sorted;
use crate::{Config, Mode};

/// A number of lines or bytes that is larger than any file.
const INFINITY: usize = 1 << 30;

/// An offset after any file: [`INFINITY`] as an offset.
const FAR: isize = 1 << 30;

/// How many line breaks the printer keeps between two items of the
/// source: one blank line at most.
const MAX_NEWLINES: usize = 2;

/// Where the last flush of a file goes up to: after everything.
const END_OF_FILE: Position = Position {
    offset: FAR,
    line: INFINITY,
    column: 0,
};

/// A source file as the parser left it.
#[derive(Clone, Copy, Debug)]
pub struct Source<'src> {
    /// The text of the file.
    pub src: &'src [u8],
    /// The tree that the parser made of `src`.
    pub tree: &'src Tree,
    /// The offset at which each line of `src` starts.
    pub lines: &'src [u32],
}

/// A place in a file. Go's `token.Position` without the file name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Position {
    /// Signed, as the column is: Go adds the indentation of a line to
    /// both, and `format.Source` makes that -1 for some lines.
    offset: isize,
    /// The line, from 1. 0 for no position.
    line: usize,
    /// The column in bytes, from 1.
    column: isize,
}

impl Position {
    const fn is_valid(self) -> bool {
        self.line > 0
    }
}

/// Go's local `line` that `recordLine` points the printer at and
/// `linesFrom` reads.
#[derive(Clone, Copy, Debug, Default)]
struct LineMark {
    /// The output line that the first token after the last
    /// [`Printer::record_line`] started on.
    line: usize,
    slot: Option<usize>,
}

/// The comments that the printer puts between the tokens.
#[derive(Clone, Copy, Debug)]
enum Comments<'src> {
    /// Every comment of the file, in source order.
    File(&'src [CommentGroup]),
    /// The doc or line comment of the node that is printed now, when a
    /// node is printed without the comments of its file.
    Node(Option<CommentGroup>),
}

impl Comments<'_> {
    fn get(self, index: usize) -> Option<CommentGroup> {
        match self {
            Self::File(groups) => groups.get(index).copied(),
            Self::Node(group) => group.filter(|_| index == 0),
        }
    }
}

/// The next comment group to print. Go's `commentInfo`.
#[derive(Clone, Copy, Debug)]
struct NextComment {
    /// The index of the group after it.
    index: usize,
    group: Option<CommentGroup>,
    /// Where it starts. [`FAR`] when there is none.
    offset: isize,
    /// Whether it has a line break in it or at its end.
    newline: bool,
}

/// Go's `printer`.
struct Printer<'src> {
    config: Config,
    source: Source<'src>,
    /// What `ast.SortImports` changed, if it ran. The lines of `source`
    /// are its lines then.
    sorted: Option<&'src Sorted<'src>>,
    /// What is printed so far, before the tab writer.
    output: Vec<u8>,
    indent: usize,
    /// Above 0 inside a composite literal.
    level: usize,
    /// Go's `noExtraBlank` and `noExtraLinebreak`.
    mode: u8,
    /// Ends the alignment of cells at the next white space.
    end_alignment: bool,
    /// Whether a line break here would end a statement.
    implied_semi: bool,
    /// The last token printed. `Illegal` after white space.
    last_tok: Token,
    /// The last token if it was `(` or `[`, else `Illegal`.
    prev_open: Token,
    /// White space that is not written yet.
    pending: Pending,
    /// Where each `//go:build` comment starts in `output`.
    go_build: Vec<usize>,
    /// Where each `// +build` comment starts in `output`.
    plus_build: Vec<usize>,
    /// The position in the source.
    pos: Position,
    /// The position in the output.
    out: Position,
    /// The value of `pos` after the last string written.
    last: Position,
    /// The slot of `lines_seen` that the next token records its output
    /// line in. Go's `linePtr`.
    line_slot: Option<usize>,
    lines_seen: Vec<usize>,
    /// With [`Comments::Node`], Go's `useNodeComments`: the comments of
    /// each node that is printed count.
    comments: Comments<'src>,
    next: NextComment,
    stack: Stack,
    /// The binary expressions whose left operands are being printed,
    /// innermost last.
    open: Vec<binary::Open>,
    /// The size in bytes of a node printed on one line, for each node
    /// that was asked for.
    node_sizes: HashMap<Node, usize>,
    places: Places,
}

/// What the file set of a printer knows of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Places {
    /// Where each node is.
    Known,
    /// Nothing: no node has a line.
    Unknown,
}

/// Go's `noExtraBlank`: no blank after a `/* */` comment.
const NO_EXTRA_BLANK: u8 = 1;
/// Go's `noExtraLinebreak`: no line break after a `/* */` comment.
const NO_EXTRA_LINEBREAK: u8 = 2;

impl<'src> Printer<'src> {
    /// A printer with room for `capacity` bytes of output.
    fn new(config: Config, source: Source<'src>, capacity: usize) -> Self {
        let start = Position {
            offset: 0,
            line: 1,
            column: 1,
        };
        Self {
            config,
            source,
            sorted: None,
            output: Vec::with_capacity(capacity),
            indent: 0,
            level: 0,
            mode: 0,
            end_alignment: false,
            implied_semi: false,
            last_tok: Token::Illegal,
            prev_open: Token::Illegal,
            pending: Pending::default(),
            go_build: Vec::new(),
            plus_build: Vec::new(),
            pos: start,
            out: start,
            last: Position::default(),
            line_slot: None,
            lines_seen: Vec::new(),
            comments: Comments::Node(None),
            next: NextComment {
                index: 0,
                group: None,
                offset: FAR,
                newline: false,
            },
            stack: Stack::UNLIMITED,
            open: Vec::new(),
            node_sizes: HashMap::new(),
            places: Places::Known,
        }
    }

    /// Go's `posFor`.
    fn pos_for(&self, pos: Pos) -> Position {
        let offset = pos.offset();
        if self.places == Places::Unknown || !pos.is_valid() || offset > self.source.src.len() {
            // Go's file set knows no file for a position past the end,
            // and one without files knows none at all.
            return Position::default();
        }
        let at = line_column(self.source.lines, u32::try_from(offset).unwrap_or(u32::MAX));
        Position {
            offset: offset.cast_signed(),
            line: usize::try_from(at.line).map_or(INFINITY, |line| line + 1),
            column: isize::try_from(at.column).map_or(FAR, |column| column + 1),
        }
    }

    /// Go's `lineFor`.
    fn line_for(&self, pos: Pos) -> usize {
        self.pos_for(pos).line
    }

    /// Go's `recordLine`: the next token stores the output line it starts
    /// on in `mark`.
    fn record_line(&mut self, mark: &mut LineMark) {
        self.settle(mark);
        mark.slot = Some(self.lines_seen.len());
        self.lines_seen.push(0);
        self.line_slot = mark.slot;
    }

    /// Go's `linesFrom` for the line of `mark`: how many lines the output
    /// has moved on since.
    fn lines_from(&mut self, mark: &mut LineMark) -> usize {
        self.settle(mark);
        self.out.line.saturating_sub(mark.line)
    }

    /// Go's `line++` on the variable of `mark`.
    fn skip_line(&mut self, mark: &mut LineMark) {
        self.settle(mark);
        mark.line += 1;
    }

    /// Moves the line that a token stored for `mark` into it. A mark
    /// whose token has not come keeps the line it had, as Go's variable
    /// does. Every mark taken after this one belongs to a node inside the
    /// one that holds it, which is printed by now, so their slots go.
    fn settle(&mut self, mark: &mut LineMark) {
        let Some(slot) = mark.slot.take() else {
            return;
        };
        if let Some(&line) = self.lines_seen.get(slot).filter(|&&line| line != 0) {
            mark.line = line;
        }
        self.lines_seen.truncate(slot);
    }

    /// Go's `Comment.Slash`: where `comment` starts, which is not its
    /// place in the source if sorting the imports moved it.
    fn slash(&self, comment: Comment) -> Pos {
        self.sorted
            .map_or(comment.slash, |sorted| sorted.slash(comment))
    }

    /// Go's `Comment.End`: the position after the text without its
    /// carriage returns.
    fn comment_end(&self, comment: Comment) -> Pos {
        self.slash(comment).plus(comment_size(comment))
    }

    /// The text of `comment` as it is in the source, carriage returns
    /// included.
    fn raw(&self, comment: Comment) -> &'src [u8] {
        let range = comment.slash.offset()..comment.end.offset();
        self.source.src.get(range).unwrap_or_default()
    }
}

/// The length of Go's `Comment.Text`: the text without its carriage
/// returns.
fn comment_size(comment: Comment) -> u32 {
    let length = comment.end.offset().saturating_sub(comment.slash.offset());
    u32::try_from(length)
        .unwrap_or(u32::MAX)
        .saturating_sub(comment.carriage_returns)
}

/// Whether the text of a comment is a `//` comment, not a `/* */` one.
fn is_line(text: &[u8]) -> bool {
    text.get(1) == Some(&b'/')
}

/// The node that a printer starts from: what Go's `Fprint` is given.
#[derive(Clone, Copy, Debug)]
pub enum Root<'src> {
    /// The file, after `ast.SortImports` where that left something.
    File(Option<&'src Sorted<'src>>),
    /// One expression, without the comments of the file: only the
    /// comments that belong to its own nodes are printed, as Go does
    /// for a node that is no file.
    Expr(ExprId),
    /// One expression as [`Root::Expr`] has it, printed with a file
    /// set that knows no file, so that no node has a line: Go's
    /// `Fprint` with a file set of its own.
    Bare(ExprId),
    /// One expression with the comment groups given, which are some of
    /// the file's, in source order: Go's `Fprint` of a
    /// `printer.CommentedNode`. It prints those of them that start
    /// before the end of the expression and end at or after its start.
    Commented(ExprId, &'src [CommentGroup]),
    /// One declaration without its doc comment, and without the
    /// comments of the file as [`Root::Expr`] has it.
    Decl(DeclId),
    /// One type spec without its comments, and without the comments
    /// of the file as [`Root::Expr`] has it.
    TypeSpec(Id<TypeSpec>),
    /// One statement, without the comments of the file as
    /// [`Root::Expr`] has it.
    Stmt(StmtId),
}

/// Where the comment group `group` starts and ends, as offsets: Go's
/// `CommentGroup.Pos` and `End`, which count a comment without its
/// carriage returns.
fn group_span(tree: &Tree, group: CommentGroup) -> (usize, usize) {
    let list = tree.list(group.list);
    let start = list.first().map_or(0, |first| first.slash.offset());
    let end = list.last().map_or(0, |last| {
        let returns = usize::try_from(last.carriage_returns).unwrap_or(usize::MAX);
        last.end.offset().saturating_sub(returns)
    });
    (start, end)
}

/// Prints the expression `x` with those of `groups` that touch it, as
/// Go's `CommentedNode` does: the groups that end before `x` or start
/// after it are left out.
fn commented<'src>(p: &mut Printer<'src>, x: ExprId, groups: &'src [CommentGroup]) {
    let tree = p.source.tree;
    let (start, end) = (
        tree.pos(Node::Expr(x)).offset(),
        tree.end(Node::Expr(x)).offset(),
    );
    let span = |group: &CommentGroup| group_span(tree, *group);
    let first = groups
        .iter()
        .take_while(|group| span(group).1 < start)
        .count();
    let within = groups.get(first..).unwrap_or_default();
    let last = first
        + within
            .iter()
            .take_while(|group| span(group).0 < end)
            .count();
    let kept = groups.get(first..last).unwrap_or_default();
    if !kept.is_empty() {
        p.comments = Comments::File(kept);
        comments::next_comment(p);
    }
    exprs::expr(p, x);
}

/// Prints `root` within the stack that `stack` allows. `None` when
/// that is not enough.
fn attempt<'src>(
    config: Config,
    source: Source<'src>,
    root: Root<'src>,
    stack: Stack,
) -> Option<Vec<u8>> {
    let (sorted, length) = match root {
        Root::File(sorted) => (sorted, source.src.len()),
        Root::Expr(_)
        | Root::Bare(_)
        | Root::Commented(..)
        | Root::Decl(_)
        | Root::TypeSpec(_)
        | Root::Stmt(_) => (None, 64),
    };
    let lines = sorted.map_or(source.lines, Sorted::lines);
    let mut p = Printer::new(config, Source { lines, ..source }, length + length / 4);
    p.sorted = sorted;
    p.stack = stack;
    if matches!(root, Root::Bare(_)) {
        p.places = Places::Unknown;
    }
    match root {
        Root::File(_) => {
            let groups = sorted.map_or_else(|| source.tree.all::<CommentGroup>(), Sorted::groups);
            if !groups.is_empty() {
                // For a file without comments Go's list is nil, and the
                // comments of nodes count: there are none.
                p.comments = Comments::File(groups);
            }
            comments::next_comment(&mut p);
            decls::file(&mut p);
        }
        // A printer without the comments of the file has no next
        // comment to find.
        Root::Expr(x) | Root::Bare(x) => exprs::expr(&mut p, x),
        Root::Commented(x, groups) => commented(&mut p, x, groups),
        Root::Decl(d) => decls::undocumented(&mut p, d),
        Root::TypeSpec(s) => decls::uncommented(&mut p, s),
        Root::Stmt(s) => {
            // A labeled statement takes back one level of indentation.
            if let Stmt::Labeled(_) = s.kind() {
                p.indent = 1;
            }
            stmts::stmt(&mut p, s, false);
        }
    }
    if p.stack.is_spent() {
        return None;
    }
    // The end of the file is like a line break.
    p.implied_semi = false;
    comments::flush(&mut p, END_OF_FILE, Token::Eof);
    gobuild::fix_go_build_lines(&mut p);
    Some(layout(config, &p.output))
}

/// The last two steps: the tab writer, which lines up the cells of
/// `output`, and the trimmer.
fn layout(config: Config, output: &[u8]) -> Vec<u8> {
    let mut trimmer = Trimmer::with_capacity(output.len());
    if config.mode.has(Mode::RAW_FORMAT) {
        trimmer.put(output);
        return trimmer.finish();
    }
    let tabs = config.mode.has(Mode::TAB_INDENT);
    let blanks = config.mode.has(Mode::USE_SPACES);
    let discard = Flags::DISCARD_EMPTY_COLUMNS;
    let layout = Layout {
        minwidth: if tabs { 0 } else { config.tabwidth },
        tabwidth: config.tabwidth,
        padding: 1,
        padchar: if blanks { b' ' } else { b'\t' },
        flags: if tabs {
            discard | Flags::TAB_INDENT
        } else {
            discard
        },
    };
    let mut writer = Writer::new(trimmer, layout);
    writer.write(output);
    writer.flush();
    writer.into_output().finish()
}
