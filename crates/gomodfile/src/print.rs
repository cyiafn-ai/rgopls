//! The printer: the tree to a file in standard style, as Go's
//! `modfile/print.go`.

use gounicode::trim_space;

use crate::tree::{Comments, FileSyntax, Line, LineBlock, Paren, Run, Stmt, Text};

/// The file in standard style: one space between tokens, tabs inside
/// blocks, one blank line between statements, no blank line at the end.
#[must_use]
pub fn format(file: &FileSyntax) -> Vec<u8> {
    let mut printer = Printer {
        file,
        out: Vec::with_capacity(file.bytes.len()),
        pending: Vec::new(),
        margin: 0,
    };
    printer.file();
    let mut out = printer.out;
    while out.as_slice() == b"\n" || out.ends_with(b"\n\n") {
        out.pop();
    }
    out
}

/// The state of printing one file.
struct Printer<'a> {
    file: &'a FileSyntax,
    out: Vec<u8>,
    /// End-of-line comments to print when the current line ends.
    pending: Vec<Text>,
    /// How many tabs a line starts with.
    margin: usize,
}

impl Printer<'_> {
    /// Prints a comment without the white space around it.
    fn comment(&mut self, text: Text) {
        self.out.extend_from_slice(trim_space(self.file.text(text)));
    }

    /// Prints the tabs of the margin.
    fn tabs(&mut self) {
        self.out.resize(self.out.len() + self.margin, b'\t');
    }

    /// Removes the spaces and tabs at the end of the output.
    fn trim(&mut self) {
        while matches!(self.out.last(), Some(b'\t' | b' ')) {
            self.out.pop();
        }
    }

    /// Ends the current line after its pending comments, and starts the
    /// next one at the margin. It never makes a blank line at the top of
    /// the file or a second blank line in a row.
    fn newline(&mut self) {
        let mut pending = std::mem::take(&mut self.pending);
        if !pending.is_empty() {
            self.out.push(b' ');
        }
        for (index, &text) in pending.iter().enumerate() {
            if index > 0 {
                self.trim();
                self.out.push(b'\n');
                self.tabs();
            }
            self.comment(text);
        }
        pending.clear();
        self.pending = pending;
        self.trim();
        if !(self.out.is_empty() || self.out.ends_with(b"\n\n")) {
            self.out.push(b'\n');
        }
        self.tabs();
    }

    /// Prints the whole-line comments before a node, each on a line at
    /// the margin.
    fn before(&mut self, comments: &Comments) {
        if comments.before.is_empty() {
            return;
        }
        self.trim();
        if !(self.out.is_empty() || self.out.ends_with(b"\n")) {
            self.out.push(b'\n');
        }
        self.tabs();
        let file = self.file;
        for comment in file.comments(comments.before) {
            self.comment(comment.token);
            self.newline();
        }
    }

    /// Keeps the end-of-line comments of a node for the end of the line.
    fn queue(&mut self, comments: &Comments) {
        let suffix = self.file.comments(comments.suffix);
        self.pending
            .extend(suffix.iter().map(|comment| comment.token));
    }

    /// Prints tokens with one space between them, and none inside
    /// brackets or before a comma.
    fn tokens(&mut self, tokens: Run) {
        let file = self.file;
        let mut space = false;
        for &token in file.tokens(tokens) {
            let text = file.text(token);
            if space && !matches!(text, b"," | b")" | b"]" | b"}") {
                self.out.push(b' ');
            }
            self.out.extend_from_slice(text);
            space = !matches!(text, b"(" | b"[" | b"{");
        }
    }

    fn line(&mut self, line: &Line) {
        self.before(&line.comments);
        self.tokens(line.tokens);
        self.queue(&line.comments);
    }

    fn paren(&mut self, paren: &Paren, mark: u8) {
        self.before(&paren.comments);
        self.out.push(mark);
        self.queue(&paren.comments);
    }

    fn block(&mut self, block: &LineBlock) {
        self.before(&block.comments);
        self.tokens(block.tokens);
        self.out.push(b' ');
        self.paren(&block.lparen, b'(');
        self.margin += 1;
        for line in &block.lines {
            self.newline();
            self.line(line);
        }
        self.margin -= 1;
        self.newline();
        self.paren(&block.rparen, b')');
        self.queue(&block.comments);
    }

    fn file(&mut self) {
        let file = self.file;
        for comment in file.before() {
            self.comment(comment.token);
            self.newline();
        }
        let mut stmts = file.stmts.iter().peekable();
        while let Some(stmt) = stmts.next() {
            match stmt {
                Stmt::Comments(block) => {
                    self.before(&block.comments);
                    self.queue(&block.comments);
                }
                Stmt::Line(line) => {
                    self.line(line);
                    self.newline();
                }
                Stmt::Block(block) => {
                    self.block(block);
                    self.newline();
                }
            }
            if stmts.peek().is_some() {
                self.newline();
            }
        }
    }
}
