//! The syntax tree of a `go.mod` or `go.work` file.
//!
//! The tree is compact: a place is a byte offset, and the tokens and
//! comments of every node are runs of two lists that the [`FileSyntax`]
//! holds. A node is a few words and owns nothing but the lines of a block.

/// A `usize` as the tree stores it. [`fits`] holds for every parsed file,
/// so nothing saturates.
fn narrow(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// A stored number as a `usize`.
fn widen(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// Whether a file of `len` bytes fits the tree's 32-bit offsets, with one
/// value left for [`Pos::NOWHERE`].
pub fn fits(len: usize) -> bool {
    u32::try_from(len).is_ok_and(|len| len < u32::MAX)
}

/// A place in a file as Go's `modfile.Position` describes it, which
/// [`FileSyntax::position`] works out from a [`Pos`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    /// The line, from 1.
    pub line: usize,
    /// The character in the line, from 1. A byte that is not UTF-8 counts
    /// as one character.
    pub rune: usize,
    /// The byte in the file, from 0.
    pub byte: usize,
}

impl Position {
    /// The position of the byte `byte` of `source`.
    pub(crate) fn of(source: &[u8], byte: usize) -> Self {
        let before = source.get(..byte).unwrap_or(source);
        let mut lines = before.rsplit(|&found| found == b'\n');
        let last = lines.next().unwrap_or_default();
        Self {
            line: 1 + lines.count(),
            rune: 1 + gounicode::rune_count(last),
            byte,
        }
    }
}

/// A place in a file: a byte offset, or nowhere. The blank lines of a
/// block are nowhere, and so is a node that an edit made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos(u32);

impl Pos {
    /// No place.
    pub(crate) const NOWHERE: Self = Self(u32::MAX);

    /// The place of a byte.
    pub(crate) fn at(byte: usize) -> Self {
        Self(narrow(byte))
    }

    /// Whether this is a place in the file.
    #[must_use]
    pub const fn is_known(self) -> bool {
        self.0 != u32::MAX
    }

    /// The byte offset. Nowhere is 0, as in Go, where the position of
    /// such a node is all zeros.
    #[must_use]
    pub fn byte(self) -> usize {
        if self.is_known() { widen(self.0) } else { 0 }
    }
}

/// The text of a token or a comment: a range of the bytes that the
/// [`FileSyntax`] holds, read with [`FileSyntax::text`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Text {
    start: u32,
    end: u32,
}

impl Text {
    /// The text from the byte `start` to the byte `end`.
    pub(crate) fn new(start: usize, end: usize) -> Self {
        Self {
            start: narrow(start),
            end: narrow(end),
        }
    }

    /// Whether the text has no bytes.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// How many bytes the text has.
    #[must_use]
    pub fn len(self) -> usize {
        widen(self.end.saturating_sub(self.start))
    }

    /// The bytes `from..to` of the text, cut to fit it.
    pub(crate) fn part(self, from: usize, to: usize) -> Self {
        let to = self.start.saturating_add(narrow(to)).min(self.end);
        let start = self.start.saturating_add(narrow(from)).min(to);
        Self { start, end: to }
    }
}

/// Some tokens or some comments in a row: a range of one of the two lists
/// that the [`FileSyntax`] holds, read with [`FileSyntax::tokens`] or
/// [`FileSyntax::comments`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Run {
    start: u32,
    len: u32,
}

impl Run {
    /// The run of `len` elements from the element `start`.
    pub(crate) fn new(start: usize, len: usize) -> Self {
        Self {
            start: narrow(start),
            len: narrow(len),
        }
    }

    /// How many elements the run has.
    #[must_use]
    pub fn len(self) -> usize {
        widen(self.len)
    }

    /// Whether the run has no elements.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    /// Where the first element is in its list, when there is one.
    pub(crate) fn first(self) -> Option<usize> {
        (!self.is_empty()).then(|| widen(self.start))
    }

    /// Where the element `index` of the run is in its list.
    pub(crate) fn at(self, index: usize) -> usize {
        widen(self.start) + index
    }

    /// The run without its first `count` elements.
    pub(crate) fn skip(self, count: usize) -> Self {
        let count = narrow(count).min(self.len);
        Self {
            start: self.start + count,
            len: self.len - count,
        }
    }

    /// The first `count` elements of the run.
    pub(crate) fn take(self, count: usize) -> Self {
        Self {
            start: self.start,
            len: narrow(count).min(self.len),
        }
    }

    /// The elements of this run and then those of `other`, as one run of
    /// `list`. They are copied to the end of the list only when both runs
    /// have elements and `other` does not start where this one ends.
    pub(crate) fn join<T: Copy>(self, other: Self, list: &mut Vec<T>) -> Self {
        if self.is_empty() || other.is_empty() {
            return if self.is_empty() { other } else { self };
        }
        if self.start + self.len == other.start {
            return Self {
                start: self.start,
                len: self.len + other.len,
            };
        }
        let both = [self.of(list), other.of(list)].concat();
        let start = list.len();
        list.extend_from_slice(&both);
        Self::new(start, both.len())
    }

    /// The elements of the run in `list`.
    fn of<T>(self, list: &[T]) -> &[T] {
        let start = widen(self.start);
        list.get(start..start + self.len()).unwrap_or_default()
    }
}

/// One `//` comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Comment {
    /// Where the comment starts.
    pub start: Pos,
    /// The comment from its `//` to the end of the line, without the line
    /// ending.
    pub token: Text,
    /// Whether the comment follows a token on its line.
    pub suffix: bool,
}

impl Comment {
    /// The blank line between the lines of a block, which Go keeps as an
    /// empty comment at no position.
    pub(crate) const BLANK: Self = Self {
        start: Pos::NOWHERE,
        token: Text { start: 0, end: 0 },
        suffix: false,
    };
}

/// The comments that belong to one node of the tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Comments {
    /// Whole-line comments before the node.
    pub before: Run,
    /// End-of-line comments after the node.
    pub suffix: Run,
}

/// A run of whole-line comments that no statement follows directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommentBlock {
    /// The comments, in `before`.
    pub comments: Comments,
    /// Where the first comment starts.
    pub start: Pos,
}

/// One line of tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// The comments on and around the line.
    pub comments: Comments,
    /// Where the first token starts.
    pub start: Pos,
    /// The tokens. A line inside a block does not repeat the block's verb.
    pub tokens: Run,
    /// Whether the line is inside a [`LineBlock`].
    pub in_block: bool,
    /// Where the last token ends.
    pub end: Pos,
}

/// A parenthesis of a block, which is a place for comments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paren {
    /// For `(`, the comment after it. For `)`, the comments on the lines
    /// before it and the one after it.
    pub comments: Comments,
    /// Where the parenthesis is.
    pub pos: Pos,
}

impl Paren {
    /// A parenthesis at the byte `at` with no comments yet.
    pub(crate) fn at(at: usize) -> Self {
        Self {
            comments: Comments::default(),
            pos: Pos::at(at),
        }
    }
}

/// A factored block of lines, such as `require ( ... )`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineBlock {
    /// The comments before the block.
    pub comments: Comments,
    /// Where the first token starts.
    pub start: Pos,
    /// The opening parenthesis.
    pub lparen: Paren,
    /// The tokens before the parenthesis: the verb.
    pub tokens: Run,
    /// The lines of the block.
    pub lines: Vec<Line>,
    /// The closing parenthesis.
    pub rparen: Paren,
}

/// A top-level statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stmt {
    /// Comments on their own.
    Comments(CommentBlock),
    /// A single line.
    Line(Line),
    /// A block of lines.
    Block(Box<LineBlock>),
}

impl Stmt {
    /// The comments of the statement.
    #[must_use]
    pub const fn comments(&self) -> &Comments {
        match self {
            Self::Comments(block) => &block.comments,
            Self::Line(line) => &line.comments,
            Self::Block(block) => &block.comments,
        }
    }

    /// The comments of the statement, to change them.
    pub const fn comments_mut(&mut self) -> &mut Comments {
        match self {
            Self::Comments(block) => &mut block.comments,
            Self::Line(line) => &mut line.comments,
            Self::Block(block) => &mut block.comments,
        }
    }

    /// The bytes where the statement starts and ends, without its
    /// comments. A comment block ends where it starts, as in Go.
    #[must_use]
    pub fn span(&self) -> (usize, usize) {
        match self {
            Self::Comments(block) => (block.start.byte(), block.start.byte()),
            Self::Line(line) => (line.start.byte(), line.end.byte()),
            Self::Block(block) => (block.start.byte(), block.rparen.pos.byte() + 1),
        }
    }
}

/// Which [`Line`] of a tree a directive was read from: Go's `Syntax`
/// pointer. [`FileSyntax::line`] finds the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LineId {
    stmt: u32,
    /// The line of a block, or [`Self::ALONE`].
    line: u32,
}

impl LineId {
    /// What `line` is for a statement that is a line itself.
    const ALONE: u32 = u32::MAX;

    /// The line that is the statement `stmt`.
    pub(crate) fn alone(stmt: usize) -> Self {
        Self {
            stmt: narrow(stmt),
            line: Self::ALONE,
        }
    }

    /// The line `line` of the block that is the statement `stmt`.
    pub(crate) fn in_block(stmt: usize, line: usize) -> Self {
        Self {
            stmt: narrow(stmt),
            line: narrow(line),
        }
    }

    /// Which statement the line is, or is in.
    pub(crate) fn stmt(self) -> usize {
        widen(self.stmt)
    }

    /// Which line of its block the line is, when it is in one.
    pub(crate) fn line(self) -> Option<usize> {
        (self.line != Self::ALONE).then(|| widen(self.line))
    }
}

/// A whole `go.mod` or `go.work` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileSyntax {
    pub(crate) name: String,
    /// The end-of-line comments that no node took.
    pub(crate) before: Run,
    pub(crate) stmts: Vec<Stmt>,
    /// The bytes that every [`Text`] of the tree is a range of: the file,
    /// and after it the tokens that reading the directives rewrote.
    pub(crate) bytes: Vec<u8>,
    /// The tokens of every line, one line after the other.
    pub(crate) tokens: Vec<Text>,
    /// The comments of every node: the whole-line ones in the order of the
    /// file, and then the end-of-line ones in that order.
    pub(crate) comments: Vec<Comment>,
}

impl FileSyntax {
    /// The name the file was parsed under, for messages.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The end-of-line comments that no node took, which Go keeps as the
    /// comments before the file.
    #[must_use]
    pub fn before(&self) -> &[Comment] {
        self.before.of(&self.comments)
    }

    /// The statements, in order.
    #[must_use]
    pub fn stmts(&self) -> &[Stmt] {
        &self.stmts
    }

    /// The bytes of a token or comment of this tree.
    #[must_use]
    pub fn text(&self, text: Text) -> &[u8] {
        let range = widen(text.start)..widen(text.end);
        self.bytes.get(range).unwrap_or_default()
    }

    /// The tokens of a line or of the head of a block of this tree.
    #[must_use]
    pub fn tokens(&self, run: Run) -> &[Text] {
        run.of(&self.tokens)
    }

    /// The comments before or after a node of this tree.
    #[must_use]
    pub fn comments(&self, run: Run) -> &[Comment] {
        run.of(&self.comments)
    }

    /// The line a directive of this tree was read from.
    #[must_use]
    pub fn line(&self, id: LineId) -> Option<&Line> {
        match self.stmts.get(widen(id.stmt))? {
            Stmt::Line(line) => (id.line == LineId::ALONE).then_some(line),
            Stmt::Block(block) => block.lines.get(widen(id.line)),
            Stmt::Comments(_) => None,
        }
    }

    /// The block that the line of a directive is in, when it is in one.
    #[must_use]
    pub fn block(&self, id: LineId) -> Option<&LineBlock> {
        match self.stmts.get(widen(id.stmt))? {
            Stmt::Block(block) => Some(block),
            Stmt::Line(_) | Stmt::Comments(_) => None,
        }
    }

    /// Adds `bytes` after the text the tree holds, for a token to be.
    pub(crate) fn add_text(&mut self, bytes: &[u8]) -> Text {
        let start = self.bytes.len();
        self.bytes.extend_from_slice(bytes);
        Text::new(start, self.bytes.len())
    }

    /// The token at `index` of the list that every [`Run`] of tokens is a
    /// range of.
    pub(crate) fn token(&self, index: usize) -> Text {
        self.tokens.get(index).copied().unwrap_or_default()
    }

    /// Makes `text` the token at `index` of that list.
    pub(crate) fn set_token(&mut self, index: usize, text: Text) {
        if let Some(token) = self.tokens.get_mut(index) {
            *token = text;
        }
    }

    /// The line, character and byte of a place in this tree, as Go
    /// reports them. Nowhere is all zeros.
    ///
    /// This reads the file up to the place. gopls needs the byte alone
    /// except in a message, and [`Pos::byte`] costs nothing.
    #[must_use]
    pub fn position(&self, pos: Pos) -> Position {
        if pos.is_known() {
            Position::of(&self.bytes, pos.byte())
        } else {
            Position::default()
        }
    }
}
