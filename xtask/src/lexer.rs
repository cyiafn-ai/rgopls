//! A small Rust lexer. It lets the checks see source the way the compiler
//! does: comments and the insides of literals never look like code.

/// What a [`Token`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A line or block comment, doc comments included.
    Comment,
    /// An identifier or keyword, raw identifiers included.
    Ident,
    /// A lifetime or loop label.
    Lifetime,
    /// A string, character or number literal.
    Literal,
    /// One punctuation character.
    Punct,
}

/// One lexeme and the line it starts on.
#[derive(Clone, Copy, Debug)]
pub struct Token<'src> {
    pub kind: Kind,
    pub text: &'src str,
    pub line: usize,
}

impl Token<'_> {
    /// Whether this is the identifier or keyword `word`.
    pub fn is_ident(&self, word: &str) -> bool {
        self.kind == Kind::Ident && self.text == word
    }

    /// Whether this is the punctuation character `symbol`.
    pub fn is_punct(&self, symbol: &str) -> bool {
        self.kind == Kind::Punct && self.text == symbol
    }
}

/// A source file split into the tokens the compiler sees and its comments.
#[derive(Debug, Default)]
pub struct Tokens<'src> {
    pub code: Vec<Token<'src>>,
    pub comments: Vec<Token<'src>>,
}

/// Lexes `source`. Malformed input never fails: an unterminated literal or
/// comment simply runs to the end of the file.
pub fn lex(source: &str) -> Tokens<'_> {
    let mut cursor = Cursor {
        source,
        offset: 0,
        line: 1,
    };
    let mut tokens = Tokens::default();
    while let Some(first) = cursor.peek() {
        let (start, line) = (cursor.offset, cursor.line);
        let Some(kind) = cursor.scan(first) else {
            continue;
        };
        let token = Token {
            kind,
            text: cursor.since(start),
            line,
        };
        if kind == Kind::Comment {
            tokens.comments.push(token);
        } else {
            tokens.code.push(token);
        }
    }
    tokens
}

/// A position in the source being lexed.
struct Cursor<'src> {
    source: &'src str,
    offset: usize,
    line: usize,
}

impl<'src> Cursor<'src> {
    /// The text not yet consumed.
    fn rest(&self) -> &'src str {
        self.source.get(self.offset..).unwrap_or_default()
    }

    /// The text consumed since `start`.
    fn since(&self, start: usize) -> &'src str {
        self.source.get(start..self.offset).unwrap_or_default()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let next = self.peek()?;
        self.offset += next.len_utf8();
        if next == '\n' {
            self.line += 1;
        }
        Some(next)
    }

    /// Consumes `prefix` if the remaining text starts with it.
    fn eat(&mut self, prefix: &str) -> bool {
        let found = self.rest().starts_with(prefix);
        if found {
            self.skip_to(self.offset + prefix.len());
        }
        found
    }

    fn eat_while<P: Fn(char) -> bool>(&mut self, keep: P) {
        while self.peek().is_some_and(&keep) {
            self.bump();
        }
    }

    fn skip_to(&mut self, offset: usize) {
        while self.offset < offset && self.bump().is_some() {}
    }

    /// Consumes one lexeme starting with `first`; whitespace yields `None`.
    fn scan(&mut self, first: char) -> Option<Kind> {
        if first.is_whitespace() {
            self.bump();
            return None;
        }
        Some(if self.rest().starts_with("//") {
            self.eat_while(|next| next != '\n');
            Kind::Comment
        } else if self.rest().starts_with("/*") {
            self.block_comment();
            Kind::Comment
        } else if first == '"' {
            self.quoted('"');
            Kind::Literal
        } else if first == '\'' {
            self.char_or_lifetime()
        } else if first.is_ascii_digit() {
            self.number();
            Kind::Literal
        } else if is_ident_start(first) {
            self.word()
        } else {
            self.bump();
            Kind::Punct
        })
    }

    /// Block comments nest.
    fn block_comment(&mut self) {
        let mut depth = 0_usize;
        loop {
            if self.eat("/*") {
                depth += 1;
            } else if self.eat("*/") {
                depth = depth.saturating_sub(1);
            } else if self.bump().is_none() {
                return;
            }
            if depth == 0 {
                return;
            }
        }
    }

    /// Consumes a literal delimited by `quote`, honouring backslash escapes.
    fn quoted(&mut self, quote: char) {
        self.bump();
        while let Some(next) = self.bump() {
            if next == '\\' {
                self.bump();
            } else if next == quote {
                return;
            }
        }
    }

    /// Consumes a raw string from its first `#` or `"` to its closing quote.
    fn raw_string(&mut self) {
        let body = self.rest().trim_start_matches('#');
        let hashes = self.rest().len() - body.len();
        let closing = format!("\"{}", "#".repeat(hashes));
        let length = body
            .get(1..)
            .and_then(|inner| inner.find(&closing))
            .map_or_else(|| self.rest().len(), |end| hashes + 1 + end + closing.len());
        self.skip_to(self.offset + length);
    }

    /// `'a'` and `'\n'` are literals; `'a` is a lifetime.
    fn char_or_lifetime(&mut self) -> Kind {
        let mut ahead = self.rest().chars().skip(1);
        let (next, after) = (ahead.next(), ahead.next());
        if next == Some('\\') || after == Some('\'') {
            self.quoted('\'');
            Kind::Literal
        } else {
            self.bump();
            self.eat_while(is_ident_continue);
            Kind::Lifetime
        }
    }

    fn number(&mut self) {
        self.eat_while(is_ident_continue);
        let mut ahead = self.rest().chars();
        if ahead.next() == Some('.') && ahead.next().is_some_and(|digit| digit.is_ascii_digit()) {
            self.bump();
            self.eat_while(is_ident_continue);
        }
    }

    /// An identifier, or a literal introduced by a prefix such as `b` or `r#`.
    fn word(&mut self) -> Kind {
        let start = self.offset;
        self.eat_while(is_ident_continue);
        let word = self.since(start);
        let raw = matches!(word, "r" | "br" | "cr");
        if raw && self.rest().trim_start_matches('#').starts_with('"') {
            self.raw_string();
            Kind::Literal
        } else if matches!(word, "b" | "c") && self.peek() == Some('"') {
            self.quoted('"');
            Kind::Literal
        } else if word == "b" && self.peek() == Some('\'') {
            self.quoted('\'');
            Kind::Literal
        } else {
            if word == "r" && self.eat("#") {
                self.eat_while(is_ident_continue);
            }
            Kind::Ident
        }
    }
}

fn is_ident_start(first: char) -> bool {
    first == '_' || first.is_alphabetic()
}

fn is_ident_continue(next: char) -> bool {
    next == '_' || next.is_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::{Kind, lex};

    fn code(source: &str) -> Vec<(Kind, &str)> {
        lex(source)
            .code
            .iter()
            .map(|token| (token.kind, token.text))
            .collect()
    }

    #[test]
    fn comments_are_kept_apart_from_code() {
        let tokens = lex("a // one\n/* two /* nested */ still */ b /// doc");
        let texts: Vec<&str> = tokens.comments.iter().map(|token| token.text).collect();
        assert_eq!(texts, ["// one", "/* two /* nested */ still */", "/// doc"]);
        assert_eq!(
            code("a // one\n/* x */ b"),
            [(Kind::Ident, "a"), (Kind::Ident, "b")]
        );
    }

    #[test]
    fn literals_hide_their_contents() {
        let cases = [
            r##""#[allow(x)]""##,
            r#""escaped \" quote""#,
            r##"r#"raw " quote"#"##,
            r###"br##"bytes "# still"##"###,
            r#"b"bytes""#,
            r#"c"cstr""#,
            r"'\''",
            "'x'",
            "b'x'",
            "1_000.5e3",
            "0xFF_u8",
        ];
        for case in cases {
            assert_eq!(
                code(case),
                [(Kind::Literal, case)],
                "{case} should be one literal"
            );
        }
    }

    #[test]
    fn lifetimes_and_raw_identifiers_are_not_literals() {
        assert_eq!(
            code("&'a r#fn 1.max"),
            [
                (Kind::Punct, "&"),
                (Kind::Lifetime, "'a"),
                (Kind::Ident, "r#fn"),
                (Kind::Literal, "1"),
                (Kind::Punct, "."),
                (Kind::Ident, "max"),
            ]
        );
    }

    #[test]
    fn lines_are_counted_through_multiline_tokens() {
        let tokens = lex("a\n/* x\n y */\n\"s\n\"\nb");
        let lines: Vec<usize> = tokens.code.iter().map(|token| token.line).collect();
        assert_eq!(lines, [1, 4, 6]);
    }

    #[test]
    fn unterminated_input_runs_to_the_end() {
        assert_eq!(code("\"open"), [(Kind::Literal, "\"open")]);
        assert_eq!(code("r#\"open"), [(Kind::Literal, "r#\"open")]);
        assert!(code("/* open").is_empty(), "an open comment is not code");
    }
}
