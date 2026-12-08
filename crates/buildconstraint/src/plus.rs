//! Reading a `// +build` line: Go's `parsePlusBuildExpr`.

use gounicode::{decode_first, fields};

use super::build::Builder;
use super::parse::is_tag_char;
use super::{Expr, Node, TooComplex};

/// How many `&&` and `||` the expression of one line may have.
const MAX_OLD_SIZE: usize = 100;

/// What stands for a word that is no tag. No build sets the tag
/// `ignore`, so the word never holds.
const IGNORE: &str = "ignore";

/// The expression that `text`, what follows `// +build`, means: the words
/// between spaces are alternatives, and the words between commas in one
/// of them must all hold.
pub fn parse_plus_build_expr(text: &[u8]) -> Result<Expr, TooComplex> {
    let mut out = Builder::default();
    let mut size = 0;
    let mut x = None;
    for clause in fields(text) {
        let mut y = None;
        for lit in clause.split(|&byte| byte == b',') {
            let z = literal(&mut out, lit);
            y = Some(join(&mut out, &mut size, y, z, Node::And)?);
        }
        if let Some(y) = y {
            x = Some(join(&mut out, &mut size, x, y, Node::Or)?);
        }
    }
    if x.is_none() {
        out.tag(IGNORE);
    }
    Ok(out.finish())
}

/// `right` alone, or joined to `left` by `operator` if there is a left
/// side, which counts against the size limit.
fn join<F>(
    out: &mut Builder,
    size: &mut usize,
    left: Option<u32>,
    right: u32,
    operator: F,
) -> Result<u32, TooComplex>
where
    F: Fn(u32, u32) -> Node,
{
    let Some(left) = left else {
        return Ok(right);
    };
    *size += 1;
    if *size > MAX_OLD_SIZE {
        return Err(TooComplex);
    }
    Ok(out.push(operator(left, right)))
}

/// The node for one word of a clause: a tag, or a tag after `!`.
fn literal(out: &mut Builder, lit: &[u8]) -> u32 {
    if lit.starts_with(b"!!") || lit == b"!" {
        return out.tag(IGNORE);
    }
    let name = lit.strip_prefix(b"!");
    let tag = out.tag(valid_tag(name.unwrap_or(lit)).unwrap_or(IGNORE));
    if name.is_some() {
        return out.push(Node::Not(tag));
    }
    tag
}

/// `word` if it is a tag.
fn valid_tag(word: &[u8]) -> Option<&str> {
    let mut rest = word;
    while let Some((ch, size)) = decode_first(rest) {
        if !is_tag_char(ch) {
            return None;
        }
        rest = rest.get(size..)?;
    }
    str::from_utf8(word).ok().filter(|word| !word.is_empty())
}
