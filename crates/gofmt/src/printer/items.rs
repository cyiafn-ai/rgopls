//! Go's `print`: the one way a token, a name, a literal or a piece of
//! white space gets into the output. White space waits until the next
//! token comes. The comments that are before that token in the source
//! are written first, among the white space, then the token.

use gosyntax::ast::{BasicLit, Id, Ident, Pos};
use gosyntax::token::Token;

use super::comments::flush;
use super::output::{nlimit, write_byte, write_string};
use super::space::{Space, write_whitespace};
use super::{MAX_NEWLINES, Printer};

/// Remembers the last token when it opens a parenthesis or a bracket.
/// Go does this before everything it prints. Only white space and
/// tokens need it: after a name, a literal or a change of the mode the
/// last token is the same or no white space, and the next call decides
/// by it alone.
fn note_open(p: &mut Printer<'_>) {
    if matches!(p.last_tok, Token::Lparen | Token::Lbrack) {
        p.prev_open = p.last_tok;
    } else if p.last_tok != Token::Illegal {
        p.prev_open = Token::Illegal;
    }
}

/// Go's `print` of a `pmode`: switches the bits `bits` of the mode.
pub const fn toggle(p: &mut Printer<'_>, bits: u8) {
    p.mode ^= bits;
}

/// Go's `print` of a `whiteSpace`.
pub fn space(p: &mut Printer<'_>, piece: Space) {
    if piece == Space::Ignore {
        // Not kept: it would get between a line break and an unindent
        // that corrects the indentation.
        return;
    }
    note_open(p);
    if p.pending.is_full() {
        // Go's buffer holds 16 pieces. A comment that follows is placed
        // without the ones written here.
        write_whitespace(p, p.pending.len());
    }
    p.pending.push(piece);
    if piece.is_linebreak() {
        // A line break changes the state now, not after the next token:
        // comments can come before that token.
        p.implied_semi = false;
    }
    p.last_tok = Token::Illegal;
}

/// Go's `setPos`: the next token is at `pos` in the source.
pub fn set_pos(p: &mut Printer<'_>, pos: Pos) {
    if pos.is_valid() {
        p.pos = p.pos_for(pos);
    }
}

/// Go's `print` of an `*ast.Ident`.
pub fn ident(p: &mut Printer<'_>, id: Id<Ident>) {
    p.last_tok = Token::Ident;
    let name = p.source.tree.get(id).name(p.source.src);
    p.implied_semi = !item(p, name, false);
}

/// Go's `print` of an `*ast.BasicLit` with the value `value`.
pub fn literal(p: &mut Printer<'_>, lit: BasicLit, value: &[u8]) {
    p.last_tok = lit.kind;
    p.implied_semi = !item(p, value, true);
}

/// The tokens that would read as another token with the one directly
/// after them: `1.`, `++`, `--`, `/*`, `<-`, `<<`, `&&` and `&^`.
const COMBINING: [Token; 6] = [
    Token::Int,
    Token::Add,
    Token::Sub,
    Token::Quo,
    Token::Lss,
    Token::And,
];

/// For each token of [`COMBINING`], the first bytes of the tokens that
/// it would combine with.
const COMBINED: [&[u8]; 6] = [b".", b"+", b"-", b"*", b"-<", b"&^"];

/// Go's `mayCombine`: whether the token `prev` and a token that starts
/// with `next` need a blank between them.
fn may_combine(prev: Token, next: u8) -> bool {
    let mut pairs = COMBINING.iter().zip(COMBINED);
    pairs.any(|(&tok, nexts)| tok == prev && nexts.contains(&next))
}

/// Go's `print` of a `token.Token`.
pub fn token(p: &mut Printer<'_>, tok: Token) {
    note_open(p);
    let text = tok.as_str().as_bytes();
    if text
        .first()
        .is_some_and(|&first| may_combine(p.last_tok, first))
    {
        p.pending.replace(Space::Blank);
    }
    let implied_semi = matches!(
        tok,
        Token::Break
            | Token::Continue
            | Token::Fallthrough
            | Token::Return
            | Token::Inc
            | Token::Dec
            | Token::Rparen
            | Token::Rbrack
            | Token::Rbrace
    );
    p.last_tok = tok;
    p.implied_semi = !item(p, text, false) && implied_semi;
}

/// Go's `print` of a string, which stands for a node that is wrong, such
/// as `BadExpr`.
pub fn text(p: &mut Printer<'_>, text: &str) {
    p.last_tok = Token::String;
    p.implied_semi = !item(p, text.as_bytes(), true);
}

/// The end of Go's `print` for anything but white space: the pending
/// comments and white space, the blank lines that the source has before
/// `data`, then `data`. Returns whether line breaks of the source went
/// before `data`: no line break after it ends a statement then, and the
/// caller says so in `implied_semi`.
fn item(p: &mut Printer<'_>, data: &[u8], literal: bool) -> bool {
    let mut broken = false;
    // Where `data` is in the source, as far as the printer knows.
    let next = p.pos;
    let flushed = flush(p, next, p.last_tok);
    // Line breaks of the source stay where they end no statement. Not in
    // `flush`: the end of the file would get them too.
    if !p.implied_semi {
        let mut count = nlimit(next.line.saturating_sub(p.pos.line));
        if flushed.wrote_newline && count == MAX_NEWLINES {
            count = MAX_NEWLINES - 1;
        }
        if count > 0 {
            write_byte(p, if flushed.dropped_ff { 0x0c } else { b'\n' }, count);
            broken = true;
        }
    }
    let line = p.out.line;
    let slot = p.line_slot.take();
    if let Some(seen) = slot.and_then(|slot| p.lines_seen.get_mut(slot)) {
        *seen = line;
    }
    write_string(p, next, data, literal);
    broken
}
