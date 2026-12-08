//! The Go version that a constraint asks for.

use super::Expr;

/// The lowest Go version that `x` implies, such as `go1.18`: Go's
/// `GoVersion`. `None` when `x` holds for a build of any version.
#[must_use]
pub fn go_version(x: &Expr) -> Option<String> {
    let minor = min_version(x, true)?;
    if minor == 0 {
        return Some("go1".to_owned());
    }
    Some(format!("go1.{minor}"))
}

/// The lowest minor version for which `x` can hold, or with `plain` false
/// for which it can fail to hold. An "and" needs the higher of its sides
/// and an "or" the lower, where no version is lower than any.
fn min_version(x: &Expr, plain: bool) -> Option<u64> {
    match x {
        Expr::And(a, b) | Expr::Or(a, b) => {
            let (a, b) = (min_version(a, plain), min_version(b, plain));
            if matches!(x, Expr::And(..)) == plain {
                a.max(b)
            } else {
                a.min(b)
            }
        }
        Expr::Not(inner) => min_version(inner, !plain),
        Expr::Tag(_) if !plain => None,
        Expr::Tag(tag) if tag.as_ref() == "go1" => Some(0),
        Expr::Tag(tag) => {
            // Go reads what follows the first `go1.` anywhere in the tag.
            let (_, digits) = tag.split_once("go1.")?;
            // As Go's `Atoi` does, this takes a sign, and a negative
            // number is no version.
            u64::try_from(digits.parse::<i64>().ok()?).ok()
        }
    }
}
