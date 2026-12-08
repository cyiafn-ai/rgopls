//! The syntax tree of a `go.mod` or `go.work` file.

/// A place in a file, as Go's `modfile.Position`.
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
    /// The start of a file.
    pub(crate) const START: Self = Self {
        line: 1,
        rune: 1,
        byte: 0,
    };

    /// The place one ASCII character further, which is where a parenthesis
    /// that starts here ends.
    #[must_use]
    pub const fn after_paren(self) -> Self {
        Self {
            line: self.line,
            rune: self.rune + 1,
            byte: self.byte + 1,
        }
    }
}

/// The text of a token or a comment: a range of the bytes that the
/// [`FileSyntax`] holds, read with [`FileSyntax::text`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Text {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

impl Text {
    /// Whether the text has no bytes.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// One `//` comment.
///
/// A comment with an empty token and the zero position stands for a blank
/// line between the lines of a block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Comment {
    /// Where the comment starts.
    pub start: Position,
    /// The comment from its `//` to the end of the line, without the line
    /// ending.
    pub token: Text,
    /// Whether the comment follows a token on its line.
    pub suffix: bool,
}

/// The comments that belong to one node of the tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comments {
    /// Whole-line comments before the node.
    pub before: Vec<Comment>,
    /// End-of-line comments after the node.
    pub suffix: Vec<Comment>,
}

/// A run of whole-line comments that no statement follows directly.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommentBlock {
    /// The comments, in `before`.
    pub comments: Comments,
    /// Where the first comment starts.
    pub start: Position,
}

/// One line of tokens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// The comments on and around the line.
    pub comments: Comments,
    /// Where the first token starts.
    pub start: Position,
    /// The tokens. A line inside a block does not repeat the block's verb.
    pub tokens: Vec<Text>,
    /// Whether the line is inside a [`LineBlock`].
    pub in_block: bool,
    /// Where the last token ends.
    pub end: Position,
}

/// A parenthesis of a block, which is a place for comments.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paren {
    /// For `(`, the comment after it. For `)`, the comments on the lines
    /// before it and the one after it.
    pub comments: Comments,
    /// Where the parenthesis is.
    pub pos: Position,
}

/// A factored block of lines, such as `require ( ... )`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineBlock {
    /// The comments before the block.
    pub comments: Comments,
    /// Where the first token starts.
    pub start: Position,
    /// The opening parenthesis.
    pub lparen: Paren,
    /// The tokens before the parenthesis: the verb.
    pub tokens: Vec<Text>,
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

    /// Where the statement starts and ends, without its comments. A
    /// comment block ends where it starts, as in Go.
    #[must_use]
    pub const fn span(&self) -> (Position, Position) {
        match self {
            Self::Comments(block) => (block.start, block.start),
            Self::Line(line) => (line.start, line.end),
            Self::Block(block) => (block.start, block.rparen.pos.after_paren()),
        }
    }
}

/// A whole `go.mod` or `go.work` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileSyntax {
    pub(crate) name: String,
    pub(crate) comments: Comments,
    pub(crate) stmts: Vec<Stmt>,
    /// The bytes that every [`Text`] of the tree is a range of.
    pub(crate) bytes: Vec<u8>,
}

impl FileSyntax {
    /// The name the file was parsed under, for messages.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The end-of-line comments that no node took, in `before`.
    #[must_use]
    pub const fn comments(&self) -> &Comments {
        &self.comments
    }

    /// The statements, in order.
    #[must_use]
    pub fn stmts(&self) -> &[Stmt] {
        &self.stmts
    }

    /// The bytes of a token or comment of this tree.
    #[must_use]
    pub fn text(&self, text: Text) -> &[u8] {
        self.bytes.get(text.start..text.end).unwrap_or_default()
    }
}
