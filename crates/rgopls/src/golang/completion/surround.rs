//! The name around the place and how labels match what is typed of it:
//! gopls's `Selection`, `setSurrounding`, `containingIdent`,
//! `scanToken`, `inferSelector` and the matchers.

use gofuzzy::Matcher as Fuzzy;
use gosyntax::ast::{Expr, Node, Pos, Stmt};
use gosyntax::scanner::{Mode, Scanner};
use gosyntax::token::{Token, is_identifier};

use super::{Completer, Matching};

/// The name around the place: what an item replaces. gopls's
/// `Selection`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surrounding {
    /// The text of the name.
    pub content: String,
    /// The place, inside the name or at one of its ends.
    pub cursor: Pos,
    /// Where the name starts.
    pub start: Pos,
    /// Where it ends.
    pub end: Pos,
}

impl Surrounding {
    /// The part of the name before the place.
    #[must_use]
    pub fn prefix(&self) -> &str {
        self.content.get(..self.before()).unwrap_or_default()
    }

    /// The part of the name after the place.
    #[must_use]
    pub fn suffix(&self) -> &str {
        self.content.get(self.before()..).unwrap_or_default()
    }

    /// How many bytes of the name are before the place.
    fn before(&self) -> usize {
        self.cursor.offset().saturating_sub(self.start.offset())
    }
}

/// How labels match the prefix of the name: gopls's `matcher`.
#[derive(Debug)]
pub enum Matcher {
    /// gopls's fuzzy matcher.
    Fuzzy(Box<Fuzzy>),
    /// A label that starts with the text.
    Prefix(String),
    /// A label that starts with the text when lowered.
    Insensitive(String),
}

impl Matcher {
    /// How well `label` matches: above 0 where it does.
    pub fn score(&mut self, label: &str) -> f32 {
        let starts = match self {
            Self::Fuzzy(fuzzy) => return fuzzy.score(label),
            Self::Prefix(prefix) => label.starts_with(prefix.as_str()),
            Self::Insensitive(prefix) => lower(label).starts_with(prefix.as_str()),
        };
        if starts { 1.0 } else { -1.0 }
    }
}

/// `text` in lower case, as Go's `strings.ToLower`.
fn lower(text: &str) -> String {
    text.chars().map(gounicode::to_lower).collect()
}

/// A name around the place: one of the tree, or one read from the
/// tokens where the tree has none.
#[derive(Clone, Debug)]
pub struct Ident {
    /// Where it starts.
    pub pos: Pos,
    /// Its text.
    pub name: String,
}

impl Ident {
    /// Where it ends.
    fn end(&self) -> Pos {
        self.pos
            .plus(u32::try_from(self.name.len()).unwrap_or(u32::MAX))
    }
}

/// The last character of `bytes` and its length, or nothing where they
/// end in no character: Go's `utf8.DecodeLastRune`, whose error rune
/// is no letter.
fn last_char(bytes: &[u8]) -> Option<(char, usize)> {
    (1..=4.min(bytes.len())).find_map(|len| {
        let tail = bytes.get(bytes.len() - len..)?;
        let ch = std::str::from_utf8(tail).ok()?.chars().next()?;
        Some((ch, len))
    })
}

/// Whether a character may be part of a Go name.
fn in_name(ch: char) -> bool {
    gounicode::is_letter(ch) || gounicode::is_digit(ch) || ch == '_'
}

/// The name the place is in: gopls's `setSurrounding`, which also
/// picks the matcher.
pub(super) fn set_surrounding(c: &mut Completer<'_>, ident: Ident) {
    if c.surrounding.is_some() || !(ident.pos <= c.pos && c.pos <= ident.end()) {
        return;
    }
    let end = ident.end();
    let surrounding = Surrounding {
        content: ident.name,
        cursor: c.pos,
        start: ident.pos,
        end,
    };
    let prefix = surrounding.prefix().to_owned();
    c.surrounding = Some(surrounding);
    set_matcher(c, &prefix);
}

/// The matcher for the prefix `prefix`: gopls's
/// `setMatcherFromPrefix`.
fn set_matcher(c: &mut Completer<'_>, prefix: &str) {
    c.matcher = match c.opts.matching {
        Matching::Fuzzy => Matcher::Fuzzy(Box::new(Fuzzy::new(prefix))),
        Matching::CaseSensitive => Matcher::Prefix(prefix.to_owned()),
        Matching::CaseInsensitive => Matcher::Insensitive(lower(prefix)),
    };
}

/// The name around the place, or an empty one at the place: gopls's
/// `getSurrounding`.
pub(super) fn surrounding<'c>(c: &'c mut Completer<'_>) -> &'c Surrounding {
    let pos = c.pos;
    c.surrounding.get_or_insert_with(|| Surrounding {
        content: String::new(),
        cursor: pos,
        start: pos,
        end: pos,
    })
}

/// The name the place is in, which may be read from the tokens
/// where the tree has none: gopls's `containingIdent`. It also
/// notes a name before a dot that the tree lost.
pub(super) fn containing_ident(c: &mut Completer<'_>) -> Option<Ident> {
    let tree = c.tree();
    if let Some(&Node::Expr(x)) = c.path.first()
        && let Expr::Ident(id) = x.kind()
    {
        let ident = tree.get(id);
        let name = String::from_utf8_lossy(ident.name(c.src())).into_owned();
        return Some(Ident {
            pos: ident.pos,
            name,
        });
    }
    let (pos, token, lit) = scan_token(c);
    c.inferred_selector = infer_selector(c);
    let fake = Ident { pos, name: lit };
    if !pos.is_valid() {
        return None;
    }
    let bad_decl = matches!(c.path.first(), Some(&Node::Decl(decl)) if matches!(decl.kind(), gosyntax::ast::Decl::Bad(_)));
    if bad_decl || empty_switch(c) || token.is_keyword() || token == Token::Ident {
        return Some(fake);
    }
    let Some(&Node::Stmt(stmt)) = c.path.first() else {
        return None;
    };
    let Stmt::Block(block) = stmt.kind() else {
        return None;
    };
    let last = tree.list(tree.get(block).list).last()?;
    let Stmt::Expr(expr) = last.kind() else {
        return None;
    };
    let x = tree.get(expr).x;
    matches!(
        x.kind(),
        Expr::Ident(_) | Expr::Selector(_) | Expr::Index(_) | Expr::Star(_)
    )
    .then_some(fake)
}

/// The token whose text holds the place: its start, its kind and
/// its text as Go's scanner gives it. gopls's `scanToken`.
fn scan_token(c: &Completer<'_>) -> (Pos, Token, String) {
    let src = c.src();
    let mut scanner = Scanner::new(src, Mode::SkipComments);
    let at = c.pos.offset();
    loop {
        let lexeme = scanner.scan();
        let start = usize::try_from(lexeme.pos).unwrap_or(usize::MAX);
        if lexeme.token == Token::Eof || start >= at {
            return (Pos::NONE, Token::Illegal, String::new());
        }
        let token = lexeme.token;
        // Go gives the text of an inserted semicolon as a newline.
        let lit: &[u8] = if token == Token::Semicolon && scanner.text(lexeme) != b";" {
            b"\n"
        } else if token.is_literal() || token.is_keyword() || token == Token::Semicolon {
            scanner.text(lexeme)
        } else {
            b""
        };
        if !lit.is_empty() && start <= at && at <= start + lit.len() {
            let lit = String::from_utf8_lossy(lit).into_owned();
            return (Pos::at(lexeme.pos), lexeme.token, lit);
        }
    }
}

/// The name before a dot before the name at the place, where the
/// tree has no selector: gopls's `inferSelector`.
fn infer_selector(c: &Completer<'_>) -> Option<String> {
    let src = c.src();
    let back = |mut end: usize| {
        while let Some((ch, len)) = last_char(src.get(..end).unwrap_or_default()) {
            if !in_name(ch) {
                break;
            }
            end -= len;
        }
        end
    };
    let before = back(c.pos.offset());
    if before == 0 || src.get(before - 1) != Some(&b'.') {
        return None;
    }
    let start = back(before - 1);
    if start == before - 1 {
        return None;
    }
    let lhs = String::from_utf8_lossy(src.get(start..before - 1)?).into_owned();
    is_identifier(&lhs).then_some(lhs)
}

/// Whether the place is in a `switch` or `select` with an empty
/// body: gopls's `emptySwitchStmt`.
pub(super) fn empty_switch(c: &Completer<'_>) -> bool {
    let tree = c.tree();
    let (Some(&Node::Stmt(first)), Some(&Node::Stmt(second))) = (c.path.first(), c.path.get(1))
    else {
        return false;
    };
    let Stmt::Block(block) = first.kind() else {
        return false;
    };
    tree.get(block).list.is_empty()
        && matches!(
            second.kind(),
            Stmt::Switch(_) | Stmt::TypeSwitch(_) | Stmt::Select(_)
        )
}
