//! `// +build` lines: reading them, and writing an expression as them.

use gounicode::{decode_first, fields};

use super::lex::is_tag_char;
use super::{Expr, Invalid, Join, chain};

/// How many operators the lines of one file's old constraints may have.
const MAX_SIZE: usize = 100;

/// The tag that no build has. Go puts it where a line makes no sense.
fn ignore() -> Expr {
    Expr::Tag("ignore".into())
}

/// Whether `word` is a tag: not empty, and letters, digits, `_` and `.`.
fn is_valid_tag(word: &[u8]) -> bool {
    let mut rest = word;
    while let Some((ch, size)) = decode_first(rest) {
        if !is_tag_char(ch) {
            return false;
        }
        rest = rest.get(size..).unwrap_or_default();
    }
    !word.is_empty()
}

/// One term of a clause: a tag, or `!` and a tag.
fn literal(text: &[u8]) -> Expr {
    if text.starts_with(b"!!") || text == b"!" {
        return ignore();
    }
    let word = text.strip_prefix(b"!").unwrap_or(text);
    let tag = match str::from_utf8(word) {
        Ok(tag) if is_valid_tag(word) => Expr::Tag(tag.into()),
        Ok(_) | Err(_) => ignore(),
    };
    if word.len() < text.len() {
        return Expr::Not(Box::new(tag));
    }
    tag
}

/// Joins `x` and `y` with `join`, counting the operator in `size`.
fn joined(x: Option<Expr>, y: Expr, size: &mut usize, join: Join) -> Result<Expr, Invalid> {
    *size += usize::from(x.is_some());
    if *size > MAX_SIZE {
        return Err(Invalid::TooComplex);
    }
    Ok(chain(x, y, join))
}

/// Parses the clauses `text` of a `// +build` line: clauses with spaces
/// between them, of which one must hold, each a list of terms with commas
/// between them, which must all hold.
pub fn parse(text: &[u8]) -> Result<Expr, Invalid> {
    let mut size = 0;
    let mut x = None;
    for clause in fields(text) {
        let mut y = None;
        for term in clause.split(|&byte| byte == b',') {
            y = Some(joined(y, literal(term), &mut size, Expr::And)?);
        }
        if let Some(y) = y {
            x = Some(joined(x, y, &mut size, Expr::Or)?);
        }
    }
    Ok(x.unwrap_or_else(ignore))
}

/// `x`, or with `not` its negation, with every `!` moved down to a tag.
fn push_not(x: &Expr, not: bool) -> Expr {
    match x {
        Expr::Tag(_) if not => Expr::Not(Box::new(x.clone())),
        Expr::Tag(_) => x.clone(),
        Expr::Not(inner) => push_not(inner, !not),
        Expr::And(a, b) | Expr::Or(a, b) => {
            let (a, b) = (Box::new(push_not(a, not)), Box::new(push_not(b, not)));
            if matches!(x, Expr::And(..)) == not {
                Expr::Or(a, b)
            } else {
                Expr::And(a, b)
            }
        }
    }
}

/// The operands of the chain of `&&` that `x` is, added to `list`.
fn split_and<'a>(list: &mut Vec<&'a Expr>, x: &'a Expr) {
    if let Expr::And(a, b) = x {
        split_and(list, a);
        split_and(list, b);
    } else {
        list.push(x);
    }
}

/// The operands of the chain of `||` that `x` is, added to `list`.
fn split_or<'a>(list: &mut Vec<&'a Expr>, x: &'a Expr) {
    if let Expr::Or(a, b) = x {
        split_or(list, a);
        split_or(list, b);
    } else {
        list.push(x);
    }
}

/// The terms of one clause, with commas between them.
fn clause(and: &Expr) -> Result<String, Invalid> {
    let mut terms = Vec::new();
    split_and(&mut terms, and);
    let simple = |term: &&Expr| matches!(term, Expr::Tag(_) | Expr::Not(_));
    if !terms.iter().all(simple) {
        return Err(Invalid::TooComplex);
    }
    let terms: Vec<String> = terms.iter().map(ToString::to_string).collect();
    Ok(terms.join(","))
}

/// The `// +build` lines that say what `x` says: Go's `PlusBuildLines`.
///
/// # Errors
///
/// When `x` is an "and" of an "or" of an "and" of an "or", which the lines
/// cannot say.
pub fn plus_build_lines(x: &Expr) -> Result<Vec<String>, Invalid> {
    let x = push_not(x, false);
    let mut ands = Vec::new();
    split_and(&mut ands, &x);
    // One line for each operand of the outer "and", with one clause for
    // each operand of its "or".
    let mut lines = Vec::with_capacity(ands.len());
    for or in ands {
        let mut ors = Vec::new();
        split_or(&mut ors, or);
        lines.push(
            ors.into_iter()
                .map(clause)
                .collect::<Result<Vec<String>, Invalid>>()?,
        );
    }
    // Lines of one clause each say one "and", which fits on one line.
    if lines.iter().all(|line| line.len() == 1) {
        let terms: Vec<String> = lines.into_iter().flatten().collect();
        return Ok(vec![format!("// +build {}", terms.join(","))]);
    }
    Ok(lines
        .iter()
        .map(|line| format!("// +build {}", line.join(" ")))
        .collect())
}
