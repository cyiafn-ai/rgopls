//! The parser's state and the routines every production uses: reading
//! tokens, grouping comments, reporting errors and resynchronising.

use gounicode::lossy;

use super::Mode;
use super::sets::stmt_start;
use crate::ast::{
    Arena, BadExpr, Comment, CommentGroup, ExprId, Field, Id, Ident, List, Pos, SpecId, StmtId,
    Tree,
};
use crate::scanner::{
    self, Error, Lexeme, Scanner, adjusted, line_column, literal_text, strip_carriage_returns,
};
use crate::token::Token;

/// How deep productions may nest before the parser gives up, as in Go.
pub const MAX_NESTING: u32 = 100_000;

/// A parameter as it is first read: a name, a type, or both.
#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub name: Option<Id<Ident>>,
    pub ty: Option<ExprId>,
}

/// What one attempt at a parse may use.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    /// How many productions that can hold themselves may be on the stack
    /// at once.
    pub depth: u32,
    /// Whether another attempt on a larger stack follows this one. If
    /// none does, nesting deeper than `depth` counts as too deep for Go.
    pub retry: bool,
    /// How many nodes of one kind the tree may hold.
    pub nodes: usize,
}

/// Whether a parse is still going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Parsing,
    /// The parser has given up where Go's panics: past the nesting limit,
    /// or past ten errors without [`Mode::ALL_ERRORS`].
    GaveUp,
    /// The parser has given up because the recursion is deeper than the
    /// stack it runs on allows.
    OutOfStack,
}

/// A comment group and the line its last comment ends on.
#[derive(Clone, Copy)]
struct Group {
    id: Id<CommentGroup>,
    end_line: u32,
}

/// `pos` as the byte offset that scanner tables and errors use.
pub fn offset_of(pos: Pos) -> u32 {
    u32::try_from(pos.offset()).unwrap_or(u32::MAX)
}

/// The state of one parse, which the productions in the other files read.
#[derive(Debug)]
pub struct Parser<'src> {
    pub scanner: Scanner<'src>,
    /// The length of the source in bytes.
    pub source_len: u32,
    pub mode: Mode,
    pub tree: Tree,
    /// The parser's own errors, in the order it found them.
    pub errors: Vec<Error>,
    /// How many scanner errors there were when `last_error_line` was set.
    pub scanner_errors: usize,
    /// The line of the error reported last, by scanner or parser, as Go
    /// reported it. It is kept only without [`Mode::ALL_ERRORS`].
    pub last_error_line: Option<u32>,
    /// The comment group that ends on the line before the current token.
    pub lead_comment: Option<Id<CommentGroup>>,
    /// The comment group on the line of the token before the current one.
    pub line_comment: Option<Id<CommentGroup>>,
    /// The current token, or `Eof` once the parser has given up.
    pub tok: Token,
    /// Where the current token is.
    pub pos: Pos,
    pub lexeme: Lexeme,
    /// Where `advance` last stopped, and how often it stopped there.
    pub sync_pos: Pos,
    pub sync_count: u8,
    /// Below zero inside the header of a control clause, where a `{` ends
    /// the expression instead of starting a composite literal.
    pub expr_lev: i32,
    /// Whether `=` is read as a mistyped `==`.
    pub in_rhs: bool,
    pub nest_lev: u32,
    /// How many productions that can hold themselves are on the stack,
    /// and how many may be.
    pub depth: u32,
    pub budget: Budget,
    pub progress: Progress,
    /// Lists under construction. A production pushes the items of a list
    /// here and moves them to the tree once the list is complete.
    pub exprs: Vec<ExprId>,
    pub stmts: Vec<StmtId>,
    pub idents: Vec<Id<Ident>>,
    pub specs: Vec<SpecId>,
    pub fields: Vec<Field>,
    pub params: Vec<Param>,
}

impl<'src> Parser<'src> {
    /// A parser on the first token of `src` that stays within `budget`.
    pub fn new(src: &'src [u8], mode: Mode, budget: Budget) -> Self {
        let comments = if mode.has(Mode::PARSE_COMMENTS) {
            scanner::Mode::ScanComments
        } else {
            scanner::Mode::SkipComments
        };
        let start = Lexeme {
            pos: 0,
            token: Token::Illegal,
            end: 0,
        };
        let mut parser = Self {
            scanner: Scanner::new(src, comments),
            source_len: u32::try_from(src.len()).unwrap_or(u32::MAX),
            mode,
            tree: Tree::default(),
            errors: Vec::new(),
            scanner_errors: 0,
            last_error_line: None,
            lead_comment: None,
            line_comment: None,
            tok: Token::Illegal,
            pos: Pos::NONE,
            lexeme: start,
            sync_pos: Pos::NONE,
            sync_count: 0,
            expr_lev: 0,
            in_rhs: false,
            nest_lev: 0,
            depth: 0,
            budget,
            progress: Progress::Parsing,
            exprs: Vec::new(),
            stmts: Vec::new(),
            idents: Vec::new(),
            specs: Vec::new(),
            fields: Vec::new(),
            params: Vec::new(),
        };
        parser.tree.limit(budget.nodes);
        parser.next();
        parser
    }

    /// The source text of the current token.
    pub fn text(&self) -> &'src [u8] {
        self.scanner.text(self.lexeme)
    }

    /// Just after the current token.
    pub const fn end(&self) -> Pos {
        Pos::at(self.lexeme.end)
    }

    /// Whether the current token is a semicolon that the scanner put at a
    /// newline or at the end of the source.
    pub fn at_newline(&self) -> bool {
        self.tok == Token::Semicolon && self.lexeme.pos == self.lexeme.end
    }

    /// How many errors scanner and parser have reported.
    pub fn error_count(&self) -> usize {
        self.scanner.errors().len() + self.errors.len()
    }

    /// Reads the next token, comments included.
    fn scan(&mut self) {
        if self.progress == Progress::Parsing {
            self.lexeme = self.scanner.scan();
            self.tok = self.lexeme.token;
            self.pos = Pos::at(self.lexeme.pos);
        }
    }

    /// The line of `pos`, from 1, and 0 for no position. Line directives
    /// do not change it.
    fn line_for(&self, pos: Pos) -> u32 {
        if pos.is_valid() {
            line_column(self.scanner.lines(), offset_of(pos)).line + 1
        } else {
            0
        }
    }

    /// Adds the current comment to the tree and returns the line it ends
    /// on.
    fn consume_comment(&mut self) -> u32 {
        let text = self.text();
        let mut end_line = self.line_for(self.pos);
        if text.get(1) == Some(&b'*') {
            let newlines = text.iter().map(|&byte| u32::from(byte == b'\n'));
            end_line += newlines.sum::<u32>();
        }
        let stripped = if text.contains(&b'\r') {
            text.len() - strip_carriage_returns(text).len()
        } else {
            0
        };
        self.tree.push(Comment {
            slash: self.pos,
            end: self.end(),
            carriage_returns: u32::try_from(stripped).unwrap_or(0),
        });
        self.scan();
        end_line
    }

    /// Adds the comments from the current one on as one group: every
    /// comment with at most `gap` line ends between it and the one before.
    fn consume_comment_group(&mut self, gap: u32) -> Group {
        let first = self.tree.all::<Comment>().len();
        let mut end_line = self.line_for(self.pos);
        while self.tok == Token::Comment && self.line_for(self.pos) <= end_line + gap {
            end_line = self.consume_comment();
        }
        let len = self.tree.all::<Comment>().len() - first;
        let list = List::new(first, len);
        let id = self.tree.push(CommentGroup { list });
        Group { id, end_line }
    }

    /// Moves to the next token that is not a comment. The comments passed
    /// become groups, and `line_comment` and `lead_comment` are set from
    /// them.
    pub fn next(&mut self) {
        self.lead_comment = None;
        self.line_comment = None;
        let prev = self.pos;
        self.scan();
        if self.tok != Token::Comment {
            return;
        }
        if self.line_for(self.pos) == self.line_for(prev) {
            // The comment is on the line of the previous token. It is that
            // token's line comment if nothing else follows on the line.
            let group = self.consume_comment_group(0);
            let line = self.line_for(self.pos);
            if line != group.end_line || matches!(self.tok, Token::Semicolon | Token::Eof) {
                self.line_comment = Some(group.id);
            }
        }
        let mut last = None;
        while self.tok == Token::Comment {
            last = Some(self.consume_comment_group(1));
        }
        let line = self.line_for(self.pos);
        if let Some(group) = last.filter(|group| group.end_line + 1 == line) {
            self.lead_comment = Some(group.id);
        }
    }

    /// Gives up: every later token is the end of the source, so every
    /// production returns, and the caller throws the tree away.
    fn give_up(&mut self, why: Progress) {
        if self.progress == Progress::Parsing {
            self.progress = why;
            self.tok = Token::Eof;
        }
    }

    /// Reports an error at `pos`. Without [`Mode::ALL_ERRORS`], an error
    /// on the line of the one before is dropped, and the parser gives up
    /// after more than ten.
    pub fn error<M: Into<String>>(&mut self, pos: Pos, message: M) {
        if self.progress != Progress::Parsing {
            return;
        }
        // As `go/token` does, put a position past the end at the end.
        let offset = offset_of(pos).min(self.source_len);
        if !self.mode.has(Mode::ALL_ERRORS) {
            let scanned = self.scanner.errors();
            if scanned.len() > self.scanner_errors {
                self.scanner_errors = scanned.len();
                let reported = |error| self.scanner.error_place(error).line;
                self.last_error_line = scanned.last().map(reported);
            }
            // The line after line directives, as `go/token` gives it.
            let (lines, directives) = (self.scanner.lines(), self.scanner.directives());
            let line = adjusted(lines, directives, offset).line;
            if self.last_error_line == Some(line) {
                return;
            }
            if self.error_count() > 10 {
                self.give_up(Progress::GaveUp);
                return;
            }
            self.last_error_line = Some(line);
        }
        let message = message.into();
        self.errors.push(Error {
            pos: offset,
            message,
        });
    }

    /// Reports that `what` was expected at `pos`, and what is there when
    /// `pos` is the current token.
    pub fn error_expected(&mut self, pos: Pos, what: &str) {
        let mut message = format!("expected {what}");
        if pos == self.pos {
            if self.at_newline() {
                message.push_str(", found newline");
            } else if self.tok.is_literal() {
                let literal = literal_text(self.text());
                message.push_str(", found ");
                message.push_str(&lossy(&literal));
            } else {
                message.push_str(", found '");
                message.push_str(self.tok.as_str());
                message.push('\'');
            }
        }
        self.error(pos, message);
    }

    /// Moves past the current token, which should be `tok`, and returns
    /// where it is.
    pub fn expect(&mut self, tok: Token) -> Pos {
        let pos = self.pos;
        if self.tok != tok {
            self.error_expected(pos, &format!("'{}'", tok.as_str()));
        }
        self.next();
        pos
    }

    /// As [`Self::expect`], but the position is none when the token is
    /// missing.
    pub fn expect_or_none(&mut self, tok: Token) -> Pos {
        if self.tok == tok {
            self.expect(tok)
        } else {
            self.expect(tok);
            Pos::NONE
        }
    }

    /// As [`Self::expect`] for the bracket that closes a list which can end
    /// early, with a clearer error when its last line lacks its comma.
    pub fn expect_closing(&mut self, tok: Token, context: &str) -> Pos {
        if self.tok != tok && self.at_newline() {
            self.error(self.pos, format!("missing ',' before newline in {context}"));
            self.next();
        }
        self.expect(tok)
    }

    /// Moves past the semicolon that ends a statement or a declaration,
    /// and returns the line comment that belongs to what it ends. A
    /// closing `)` or `}` needs no semicolon before it.
    pub fn expect_semi(&mut self) -> Option<Id<CommentGroup>> {
        if matches!(self.tok, Token::Rparen | Token::Rbrace) {
            return None;
        }
        if self.tok != Token::Semicolon {
            self.error_expected(self.pos, "';'");
        }
        if self.at_newline() || self.tok == Token::Comma {
            // The comment is before the newline.
            let comment = self.line_comment;
            self.next();
            comment
        } else if self.tok == Token::Semicolon {
            // The comment follows the semicolon.
            self.next();
            self.line_comment
        } else {
            self.advance(stmt_start);
            None
        }
    }

    /// Whether a list goes on: at a comma, and also where a comma is
    /// missing before something other than `follow`, which is an error.
    pub fn at_comma(&mut self, context: &str, follow: Token) -> bool {
        if self.tok == Token::Comma {
            return true;
        }
        if self.tok == follow {
            return false;
        }
        let newline = if self.at_newline() {
            " before newline"
        } else {
            ""
        };
        self.error(self.pos, format!("missing ','{newline} in {context}"));
        true
    }

    /// Whether `advance` stops at the current token, which is one it
    /// looks for: not if it has stopped here ten times already.
    fn stops_here(&mut self) -> bool {
        if self.pos == self.sync_pos && self.sync_count < 10 {
            self.sync_count += 1;
            return true;
        }
        if self.pos > self.sync_pos {
            self.sync_pos = self.pos;
            self.sync_count = 0;
            return true;
        }
        false
    }

    /// Skips tokens up to one that `to` accepts, or to the end. A token
    /// it stopped at ten times is skipped as well, so that a production
    /// which consumes nothing cannot loop for ever.
    pub fn advance(&mut self, to: fn(Token) -> bool) {
        while self.tok != Token::Eof {
            if to(self.tok) && self.stops_here() {
                return;
            }
            self.next();
        }
    }

    /// Adds an expression node to the tree.
    pub fn expr<T>(&mut self, node: T) -> ExprId
    where
        T: Arena,
        ExprId: From<Id<T>>,
    {
        self.tree.push(node).into()
    }

    /// Adds a statement node to the tree.
    pub fn stmt<T>(&mut self, node: T) -> StmtId
    where
        T: Arena,
        StmtId: From<Id<T>>,
    {
        self.tree.push(node).into()
    }

    /// Adds a bad expression from `from` to the current token.
    pub fn bad_expr(&mut self, from: Pos) -> ExprId {
        let to = self.pos;
        self.expr(BadExpr { from, to })
    }

    /// Reports that the source nests deeper than Go allows, and gives up.
    fn too_deep(&mut self) {
        self.error(self.pos, "exceeded max nesting depth");
        self.give_up(Progress::GaveUp);
    }

    /// Counts one more level of nesting, as Go does at the start of the
    /// productions that can hold themselves and in the loops that build a
    /// chain of operands. Past [`MAX_NESTING`] the parser gives up.
    pub fn enter_loop(&mut self) {
        self.nest_lev += 1;
        if self.nest_lev > MAX_NESTING {
            self.too_deep();
        }
    }

    /// Enters a production that can hold itself: one more level of
    /// nesting, and one more level of recursion on the stack. Past the
    /// budget the parser gives up, to be run again on a larger stack if
    /// there is one.
    pub fn enter(&mut self) {
        self.enter_loop();
        self.depth += 1;
        if self.depth > self.budget.depth {
            if self.budget.retry {
                self.give_up(Progress::OutOfStack);
            } else {
                self.too_deep();
            }
        }
    }

    /// Leaves the production that [`Self::enter`] entered.
    pub const fn leave(&mut self) {
        self.nest_lev -= 1;
        self.depth -= 1;
    }
}

/// Moves the items of `stack` from `mark` on into `tree` as one list.
pub fn commit<T: Arena>(tree: &mut Tree, stack: &mut Vec<T>, mark: usize) -> List<T> {
    let list = tree.push_list(stack.get(mark..).unwrap_or_default());
    stack.truncate(mark);
    list
}
