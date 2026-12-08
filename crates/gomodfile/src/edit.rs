//! Edits of the tree: Go's `addLine`, `updateLine`, `markRemoved` and
//! `Cleanup` of `modfile/read.go`.
//!
//! A [`LineId`] says where a line is, so an edit that moves lines says
//! where they went: [`add_line`] with a [`Shift`], and a pass that
//! rebuilds the statements with [`Moves`].

use std::collections::HashSet;

use crate::tree::{Comments, FileSyntax, Line, LineBlock, LineId, Paren, Pos, Run, Stmt, Text};

/// The line `id` of `file`, to change it.
pub fn line_mut(file: &mut FileSyntax, id: LineId) -> Option<&mut Line> {
    match file.stmts.get_mut(id.stmt())? {
        Stmt::Line(line) => id.line().is_none().then_some(line),
        Stmt::Block(block) => block.lines.get_mut(id.line()?),
        Stmt::Comments(_) => None,
    }
}

/// Takes the tokens and the end-of-line comments off a line, as Go's
/// `markRemoved`. The line stays, and prints as nothing, until
/// [`cleanup`] drops it.
pub fn mark_removed(file: &mut FileSyntax, id: LineId) {
    if let Some(line) = line_mut(file, id) {
        line.tokens = Run::default();
        line.comments.suffix = Run::default();
    }
}

/// Adds `tokens` to the list of tokens, as one run.
fn push_tokens(file: &mut FileSyntax, tokens: &[Text]) -> Run {
    let start = file.tokens.len();
    file.tokens.extend_from_slice(tokens);
    Run::new(start, tokens.len())
}

/// Makes `tokens`, which start with the verb, the tokens of a line, as
/// Go's `updateLine`: a line of a block does not repeat the verb.
pub fn update_line(file: &mut FileSyntax, id: LineId, tokens: &[Text]) {
    let in_block = file.line(id).is_some_and(|line| line.in_block);
    let run = push_tokens(file, tokens);
    if let Some(line) = line_mut(file, id) {
        line.tokens = run.skip(usize::from(in_block));
    }
}

/// What adding a line did to the lines that were there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    /// Nothing moved.
    Nothing,
    /// The line that was the statement `stmt` is the first line of a new
    /// block there.
    Wrapped { stmt: usize },
    /// The lines of the block `stmt` from `line` on are one further.
    Opened { stmt: usize, line: usize },
}

impl Shift {
    /// Where the line that was at `id` is now.
    pub fn apply(self, id: LineId) -> LineId {
        match (self, id.line()) {
            (Self::Wrapped { stmt }, None) if stmt == id.stmt() => LineId::in_block(stmt, 0),
            (Self::Opened { stmt, line }, Some(at)) if stmt == id.stmt() && at >= line => {
                LineId::in_block(stmt, at + 1)
            }
            _ => id,
        }
    }
}

/// A line that [`add_line`] made.
#[derive(Clone, Copy, Debug)]
pub struct Added {
    /// The new line.
    pub id: LineId,
    /// What happened to the others.
    pub shift: Shift,
}

/// Where a new line goes.
enum Spot {
    /// After the line that is the statement `stmt`, in a new block of the
    /// two.
    Wrap { stmt: usize },
    /// In the block `stmt`, as its line `line`.
    Insert { stmt: usize, line: usize },
}

/// What the statement `stmt` of `file` offers a new line of `verb`: a
/// place beside a line of that verb, or at the end of a block of it.
fn beside(file: &FileSyntax, stmt: usize, verb: &[u8]) -> Option<Spot> {
    let head = match file.stmts.get(stmt)? {
        Stmt::Line(line) => line.tokens,
        Stmt::Block(block) => block.tokens,
        Stmt::Comments(_) => return None,
    };
    let first = head.first()?;
    if file.text(file.token(first)) != verb {
        return None;
    }
    Some(match file.stmts.get(stmt)? {
        Stmt::Block(block) => Spot::Insert {
            stmt,
            line: block.lines.len(),
        },
        Stmt::Line(_) | Stmt::Comments(_) => Spot::Wrap { stmt },
    })
}

/// A line of `tokens` that was not in the file.
fn new_line(file: &mut FileSyntax, tokens: &[Text], in_block: bool) -> Line {
    Line {
        comments: Comments::default(),
        start: Pos::NOWHERE,
        tokens: push_tokens(file, tokens),
        in_block,
        end: Pos::NOWHERE,
    }
}

/// A parenthesis that was not in the file.
fn new_paren() -> Paren {
    Paren {
        comments: Comments::default(),
        pos: Pos::NOWHERE,
    }
}

/// Where [`add_line`] is asked to put a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    /// After this line, which is of the same verb: in its block, or in a
    /// new block of the two.
    After(LineId),
    /// At the end of the last block of the verb, or in a new block with
    /// the last line of the verb.
    Last,
    /// At the end of the file, as a statement.
    End,
}

/// Adds a line of `tokens`, which start with the verb, as Go's `addLine`.
/// Where the file has no statement that the hint asks for, the line is a
/// statement at the end of the file.
pub fn add_line(file: &mut FileSyntax, hint: Hint, tokens: &[Text]) -> Added {
    let verb = tokens.first().map(|&verb| file.text(verb).to_vec());
    let verb = verb.unwrap_or_default();
    let spot = match hint {
        Hint::After(id) => beside(file, id.stmt(), &verb).map(|spot| match (spot, id.line()) {
            (Spot::Insert { stmt, line }, Some(at)) => Spot::Insert {
                stmt,
                line: line.min(at + 1),
            },
            (spot, _) => spot,
        }),
        Hint::Last => {
            let stmts = (0..file.stmts.len()).rev();
            stmts.into_iter().find_map(|stmt| beside(file, stmt, &verb))
        }
        Hint::End => None,
    };
    let args = tokens.get(1..).unwrap_or_default();
    match spot {
        None => {
            let line = new_line(file, tokens, false);
            file.stmts.push(Stmt::Line(line));
            Added {
                id: LineId::alone(file.stmts.len() - 1),
                shift: Shift::Nothing,
            }
        }
        Some(Spot::Wrap { stmt }) => wrap(file, stmt, args),
        Some(Spot::Insert { stmt, line }) => insert(file, stmt, line, args),
    }
}

/// Makes the line that is the statement `stmt` a block of two lines: that
/// line, and a new one of `args`.
fn wrap(file: &mut FileSyntax, stmt: usize, args: &[Text]) -> Added {
    let added = new_line(file, args, true);
    let id = LineId::in_block(stmt, 1);
    let Some(slot) = file.stmts.get_mut(stmt) else {
        return Added {
            id,
            shift: Shift::Nothing,
        };
    };
    if let Stmt::Line(old) = *slot {
        let first = Line {
            tokens: old.tokens.skip(1),
            in_block: true,
            ..old
        };
        *slot = Stmt::Block(Box::new(LineBlock {
            comments: Comments::default(),
            start: Pos::NOWHERE,
            lparen: new_paren(),
            tokens: old.tokens.take(1),
            lines: vec![first, added],
            rparen: new_paren(),
        }));
    }
    Added {
        id,
        shift: Shift::Wrapped { stmt },
    }
}

/// Puts a new line of `args` in the block `stmt`, as its line `line`.
fn insert(file: &mut FileSyntax, stmt: usize, line: usize, args: &[Text]) -> Added {
    let added = new_line(file, args, true);
    let mut shift = Shift::Nothing;
    if let Some(Stmt::Block(block)) = file.stmts.get_mut(stmt) {
        if line < block.lines.len() {
            shift = Shift::Opened { stmt, line };
        }
        block.lines.insert(line.min(block.lines.len()), added);
    }
    Added {
        id: LineId::in_block(stmt, line),
        shift,
    }
}

/// Where the lines of a tree went when its statements were rebuilt.
#[derive(Debug, Default)]
pub struct Moves {
    /// For each statement that was, where its lines start in `to`.
    base: Vec<usize>,
    /// For each line that was, in the order of the file, where it is
    /// now, when it still is.
    to: Vec<Option<LineId>>,
}

impl Moves {
    /// The moves of a tree that stays as it is.
    pub fn none(file: &FileSyntax) -> Self {
        let mut moves = Self::default();
        for (stmt, old) in file.stmts.iter().enumerate() {
            moves.base.push(moves.to.len());
            match old {
                Stmt::Comments(_) => {}
                Stmt::Line(_) => moves.to.push(Some(LineId::alone(stmt))),
                Stmt::Block(block) => {
                    let lines = 0..block.lines.len();
                    moves
                        .to
                        .extend(lines.map(|line| Some(LineId::in_block(stmt, line))));
                }
            }
        }
        moves
    }

    /// Where the line that was at `id` is now, when it still is.
    pub fn of(&self, id: LineId) -> Option<LineId> {
        let base = self.base.get(id.stmt())?;
        *self.to.get(base + id.line().unwrap_or(0))?
    }

    /// Says that the line that was at `id` is now at `to`.
    pub fn set(&mut self, id: LineId, to: LineId) {
        let base = self.base.get(id.stmt()).copied().unwrap_or(usize::MAX);
        let slot = base.checked_add(id.line().unwrap_or(0));
        if let Some(slot) = slot.and_then(|slot| self.to.get_mut(slot)) {
            *slot = Some(to);
        }
    }
}

/// The statements of a tree as a pass keeps them, and where each line
/// went.
#[derive(Default)]
struct Rebuilt {
    stmts: Vec<Stmt>,
    moves: Moves,
}

impl Rebuilt {
    /// Keeps a statement that is one line, or drops it.
    fn line(&mut self, line: Line, keep: bool) {
        let to = keep.then(|| LineId::alone(self.stmts.len()));
        self.moves.to.push(to);
        if keep {
            self.stmts.push(Stmt::Line(line));
        }
    }

    /// Keeps the lines of a block that `keep` holds for, and the block
    /// when a line is left. Returns whether one is.
    fn block<K>(&mut self, mut block: Box<LineBlock>, mut keep: K) -> bool
    where
        K: FnMut(usize, &Line) -> bool,
    {
        let (stmt, mut was, mut kept) = (self.stmts.len(), 0, 0);
        let to = &mut self.moves.to;
        block.lines.retain(|line| {
            let keep = keep(was, line);
            to.push(keep.then(|| LineId::in_block(stmt, kept)));
            was += 1;
            kept += usize::from(keep);
            keep
        });
        if kept > 0 {
            self.stmts.push(Stmt::Block(block));
        }
        kept > 0
    }

    /// Makes the block that was kept last a line, when it has one line
    /// and no comments before its `)`. The line has the comments of both
    /// and no place, as in Go.
    fn collapse(&mut self, file: &mut FileSyntax) {
        let Some(Stmt::Block(block)) = self.stmts.last() else {
            return;
        };
        let [line] = block.lines.as_slice() else {
            return;
        };
        if !block.rparen.comments.before.is_empty() {
            return;
        }
        let (outer, inner) = (block.comments, line.comments);
        let merged = Line {
            comments: Comments {
                before: outer.before.join(inner.before, &mut file.comments),
                suffix: inner.suffix.join(outer.suffix, &mut file.comments),
            },
            start: Pos::NOWHERE,
            tokens: block.tokens.join(line.tokens, &mut file.tokens),
            in_block: false,
            end: Pos::NOWHERE,
        };
        let stmt = self.stmts.len() - 1;
        // The one line that the block kept is the last that went anywhere.
        if let Some(to) = self.moves.to.iter_mut().rev().find_map(Option::as_mut) {
            *to = LineId::alone(stmt);
        }
        if let Some(last) = self.stmts.last_mut() {
            *last = Stmt::Line(merged);
        }
    }
}

/// Rebuilds the statements of `file` with the lines that `keep` holds
/// for. A block with no line left goes too, and with `collapse` a block
/// with one line left becomes a line.
fn prune<K>(file: &mut FileSyntax, keep: K, collapse: bool) -> Moves
where
    K: Fn(LineId, &Line) -> bool,
{
    let old = std::mem::take(&mut file.stmts);
    let mut rebuilt = Rebuilt::default();
    for (stmt, old) in old.into_iter().enumerate() {
        rebuilt.moves.base.push(rebuilt.moves.to.len());
        match old {
            Stmt::Comments(_) => rebuilt.stmts.push(old),
            Stmt::Line(line) => rebuilt.line(line, keep(LineId::alone(stmt), &line)),
            Stmt::Block(block) => {
                let within = |line, found: &Line| keep(LineId::in_block(stmt, line), found);
                if rebuilt.block(block, within) && collapse {
                    rebuilt.collapse(file);
                }
            }
        }
    }
    file.stmts = rebuilt.stmts;
    rebuilt.moves
}

/// Drops the lines that [`mark_removed`] emptied, the blocks that are
/// left with no line, and the parentheses of a block that is left with
/// one line and has no comment before its `)`: Go's `Cleanup`.
pub fn cleanup(file: &mut FileSyntax) -> Moves {
    prune(file, |_, line| !line.tokens.is_empty(), true)
}

/// Takes the lines `gone` out of the tree, and every block that then has
/// no line, as the end of Go's `removeDups`.
pub fn remove(file: &mut FileSyntax, gone: &HashSet<LineId>) -> Moves {
    prune(file, |id, _| !gone.contains(&id), false)
}
