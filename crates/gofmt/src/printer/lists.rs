//! Line breaks as the source has them, and lists of expressions.

use gosyntax::ast::{Expr, ExprId, Id, Ident, Pos};
use gosyntax::token::Token;

use super::exprs::{expr, expr0};
use super::items::{set_pos, space, token};
use super::output::nlimit;
use super::size::node_size;
use super::space::Space;
use super::{Position, Printer};

/// Go's `linebreak`: prints as many line breaks as get to the source
/// line `line`, `min` at least and two at most, and `ws` before the
/// first. With `new_section` the first is a formfeed. Returns 0 for no
/// line break, 1 for one newline, more for a formfeed or more than one.
pub fn linebreak(
    p: &mut Printer<'_>,
    line: usize,
    min: usize,
    ws: Space,
    new_section: bool,
) -> usize {
    let mut count = nlimit(line.saturating_sub(p.pos.line)).max(min);
    if count == 0 {
        return 0;
    }
    let mut breaks = count;
    space(p, ws);
    if new_section {
        space(p, Space::Formfeed);
        count -= 1;
        breaks += 1;
    }
    for _ in 0..count {
        space(p, Space::Newline);
    }
    breaks
}

/// Go's `exprListMode`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ListMode {
    /// Go's `commaTerm`: a comma ends the list when the token after it
    /// is on another line.
    pub comma_term: bool,
    /// Go's `noIndent`: the lines after the first are not indented.
    pub no_indent: bool,
}

/// The tokens around a list in the source, where it has such: they tell
/// whether the list starts and ends on their lines.
#[derive(Clone, Copy, Debug)]
pub struct Around {
    pub prev: Pos,
    pub next: Pos,
}

impl Around {
    pub const NOTHING: Self = Self {
        prev: Pos::NONE,
        next: Pos::NONE,
    };
}

/// Go's `identList`. With `indent`, a list of several lines is indented
/// after its first line break.
pub fn ident_list(p: &mut Printer<'_>, names: &[Id<Ident>], indent: bool) {
    let mut rows = Rows::new(p, !indent, Around::NOTHING);
    for (at, &name) in names.iter().enumerate() {
        rows.element(p, at, name.into(), 1);
    }
    rows.finish(p);
}

/// Go's `exprList`: a list of expressions, with a line break where the
/// source has one between two of them.
pub fn expr_list(
    p: &mut Printer<'_>,
    list: &[ExprId],
    depth: usize,
    mode: ListMode,
    around: Around,
) {
    let (Some(&first), Some(&back)) = (list.first(), list.last()) else {
        return;
    };
    let tree = p.source.tree;
    let mut rows = Rows::new(p, mode.no_indent, around);
    let line = p.line_for(tree.pos(first));
    if rows.prev.is_valid() && rows.prev.line == line && line == p.line_for(tree.end(back)) {
        // The whole list is on one line.
        for (at, &x) in list.iter().enumerate() {
            if at > 0 {
                // A comma is where the expression after it is: comments
                // go before it.
                set_pos(p, tree.pos(x));
                token(p, Token::Comma);
                space(p, Space::Blank);
            }
            expr0(p, x, depth);
        }
        return;
    }
    rows.several = list.len() > 1;
    // The first line break is a formfeed: what follows does not line up
    // with what is before the list.
    if rows.prev.is_valid() && rows.prev.line < line && linebreak(p, line, 0, rows.ws, true) > 0 {
        rows.ws = Space::Ignore;
        rows.after_break = 1;
    }
    for (at, &x) in list.iter().enumerate() {
        rows.element(p, at, x, depth);
    }
    if mode.comma_term && rows.next.is_valid() && p.pos.line < rows.next.line {
        // The token after the list is on a new line: a comma and a line
        // break end the list.
        token(p, Token::Comma);
        rows.finish(p);
        space(p, Space::Formfeed);
        return;
    }
    rows.finish(p);
}

/// What `exprList` keeps from one element of a list of several lines to
/// the next.
struct Rows {
    prev: Position,
    next: Position,
    no_indent: bool,
    /// Whether the list has more than one element.
    several: bool,
    /// What the next line break indents by: nothing after the first.
    ws: Space,
    /// The index after the last element that a line break followed.
    after_break: usize,
    /// The size of the last element, or of its key. 0 when it is not on
    /// one line or the tokens around the list are not known.
    size: u32,
    /// The sum of the logarithms of the sizes since the last new
    /// section, and their number: their geometric mean tells whether a
    /// key is so much longer or shorter than the ones before that lining
    /// it up with them looks bad.
    log2sum: f64,
    count: f64,
    prev_line: usize,
}

/// Larger than any line: Go's `infinity` of `exprList`.
const WIDE: usize = 1_000_000;

impl Rows {
    fn new(p: &Printer<'_>, no_indent: bool, around: Around) -> Self {
        let prev = p.pos_for(around.prev);
        Self {
            prev,
            next: p.pos_for(around.next),
            no_indent,
            several: false,
            ws: if no_indent {
                Space::Ignore
            } else {
                Space::Indent
            },
            after_break: 0,
            size: 0,
            log2sum: 0.0,
            count: 0.0,
            prev_line: prev.line,
        }
    }

    /// The size of `x` on one line, of its key when it is a pair, or 0.
    fn measure(&self, p: &mut Printer<'_>, x: ExprId) -> u32 {
        if !self.prev.is_valid() || !self.next.is_valid() {
            // Go measures here too and drops the answer.
            return 0;
        }
        let mut size = node_size(p, x.into(), WIDE);
        if size > WIDE {
            return 0;
        }
        if let Expr::KeyValue(pair) = x.kind() {
            size = node_size(p, p.source.tree.get(pair).key.into(), WIDE);
        }
        u32::try_from(size).unwrap_or(u32::MAX)
    }

    /// Whether a line break before an element of the size `self.size`
    /// ends the alignment with the lines before it, whose last element
    /// had the size `prev_size`.
    fn breaks_alignment(&self, prev_size: u32) -> bool {
        const SMALL: u32 = 40;
        const THRESHOLD: f64 = 2.5;
        if prev_size == 0 || self.size == 0 {
            return true;
        }
        if self.count == 0.0 || prev_size <= SMALL && self.size <= SMALL {
            return false;
        }
        let ratio = f64::from(self.size) / exp2ish(self.log2sum / self.count);
        THRESHOLD * ratio <= 1.0 || THRESHOLD <= ratio
    }

    /// Prints the comma before the element `at`, which is on the source
    /// line `line`, and a line break or a blank.
    fn separator(&mut self, p: &mut Printer<'_>, at: usize, line: usize, use_ff: bool) {
        token(p, Token::Comma);
        if 0 < self.prev_line && self.prev_line < line {
            // A newline keeps comments lined up. A formfeed comes where
            // `use_ff` says so or several elements were on one line.
            let breaks = linebreak(p, line, 0, self.ws, use_ff || self.after_break < at);
            if breaks > 1 {
                // A new section: the tab writer lines up nothing across
                // it, so the mean starts again.
                self.log2sum = 0.0;
                self.count = 0.0;
            }
            if breaks > 0 {
                self.ws = Space::Ignore;
                self.after_break = at + 1;
                return;
            }
        }
        space(p, Space::Blank);
    }

    /// Prints the element `x` at the index `at` of a list.
    fn element(&mut self, p: &mut Printer<'_>, at: usize, x: ExprId, depth: usize) {
        let tree = p.source.tree;
        let line = p.line_for(tree.pos(x));
        let prev_size = self.size;
        self.size = self.measure(p, x);
        let use_ff = self.breaks_alignment(prev_size);
        let needs_linebreak = 0 < self.prev_line && self.prev_line < line;
        if at > 0 {
            if !needs_linebreak {
                set_pos(p, tree.pos(x));
            }
            self.separator(p, at, line, use_ff);
        }
        if let Expr::KeyValue(pair) = x.kind()
            && self.several
            && self.size > 0
            && needs_linebreak
        {
            // A pair on one line that starts a line: its key is a cell,
            // so that the values of such lines can line up.
            let pair = tree.get(pair);
            expr(p, pair.key);
            set_pos(p, pair.colon);
            token(p, Token::Colon);
            space(p, Space::Vtab);
            expr(p, pair.value);
        } else {
            expr0(p, x, depth);
        }
        if self.size > 0 {
            self.log2sum += log2ish(self.size);
            self.count += 1.0;
        }
        self.prev_line = line;
    }

    /// Takes back the indentation of the list.
    fn finish(&self, p: &mut Printer<'_>) {
        if self.ws == Space::Ignore && !self.no_indent {
            space(p, Space::Unindent);
        }
    }
}

/// Go's `log2ish` for a size, which is 1 or more: about its binary
/// logarithm. It is `e + 2*(f-1)` for `size = f * 2^e` with `f` from a
/// half up to one, and the same on every machine.
fn log2ish(size: u32) -> f64 {
    let exponent = size.bit_width();
    // A division by a power of two is exact.
    let half = f64::from(1_u32 << exponent.saturating_sub(1));
    let fraction = f64::from(size) / half / 2.0;
    f64::from(exponent) + ((fraction - 1.0) + (fraction - 1.0))
}

/// Go's `exp2ish`: about 2 to the power of `x`, which is 0 or more. It
/// is `(1+f) * 2^n` for the whole part `n` of `x` and the rest `f`.
fn exp2ish(x: f64) -> f64 {
    // The mean of logarithms of sizes is below 32.
    let whole = (0..u32::BITS)
        .find(|&n| x < f64::from(n + 1))
        .unwrap_or(u32::BITS);
    // The bits of a power of two are its exponent alone.
    let power = f64::from_bits((1023 + u64::from(whole)) << 52);
    (1.0 + (x - f64::from(whole))) * power
}
