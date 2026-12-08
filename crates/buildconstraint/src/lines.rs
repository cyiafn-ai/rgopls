//! What an expression means in the older forms: Go's `PlusBuildLines`
//! and `GoVersion`.

use super::{Expr, Node, Span, TooComplex, at};

/// A node, read as itself or as its negation. Go's `pushNot` rewrites an
/// expression until `!` is only in front of tags. Reading each node with
/// a sign gives the same expression without building it.
#[derive(Clone, Copy)]
struct View {
    id: u32,
    negated: bool,
}

/// What a [`View`] is once the sign is pushed down to it.
enum Shape {
    Tag(Span, bool),
    And(View, View),
    Or(View, View),
}

fn shape(expr: &Expr, mut view: View) -> Shape {
    loop {
        let children = |x, y| {
            let negated = view.negated;
            (View { id: x, negated }, View { id: y, negated })
        };
        match expr.node(view.id) {
            Node::Tag(span) => return Shape::Tag(span, view.negated),
            Node::Not(x) => {
                view = View {
                    id: x,
                    negated: !view.negated,
                };
            }
            Node::And(x, y) | Node::Or(x, y) => {
                let (x, y) = children(x, y);
                // De Morgan: a negated `&&` is the `||` of the negations.
                let is_and = matches!(expr.node(view.id), Node::And(..)) != view.negated;
                return if is_and {
                    Shape::And(x, y)
                } else {
                    Shape::Or(x, y)
                };
            }
        }
    }
}

/// The operands of the chain of `&&` that `view` is, from left to right,
/// or of the chain of `||` if `and` is not set. A view that is no such
/// chain is its own one operand.
fn operands(expr: &Expr, view: View, and: bool) -> Vec<View> {
    let mut found = Vec::new();
    let mut todo = vec![view];
    while let Some(view) = todo.pop() {
        match shape(expr, view) {
            Shape::And(x, y) if and => todo.extend([y, x]),
            Shape::Or(x, y) if !and => todo.extend([y, x]),
            Shape::Tag(..) | Shape::And(..) | Shape::Or(..) => found.push(view),
        }
    }
    found
}

/// The words of one `// +build` line for `view`: each is a clause, the
/// tags between its commas.
fn clauses(expr: &Expr, view: View) -> Result<Vec<String>, TooComplex> {
    let mut words = Vec::new();
    for alternative in operands(expr, view, false) {
        let mut word = String::new();
        for literal in operands(expr, alternative, true) {
            let Shape::Tag(span, negated) = shape(expr, literal) else {
                return Err(TooComplex);
            };
            if !word.is_empty() {
                word.push(',');
            }
            if negated {
                word.push('!');
            }
            word.push_str(expr.tag(span));
        }
        words.push(word);
    }
    Ok(words)
}

pub fn plus_build_lines(expr: &Expr) -> Result<Vec<String>, TooComplex> {
    let root = View {
        id: expr.root(),
        negated: false,
    };
    let mut lines = Vec::new();
    for line in operands(expr, root, true) {
        lines.push(clauses(expr, line)?);
    }
    if lines.iter().all(|words| words.len() == 1) {
        // No line has alternatives, so one line with commas says it all.
        let word = lines.concat().join(",");
        return Ok(vec![format!("// +build {word}")]);
    }
    let lines = lines
        .iter()
        .map(|words| format!("// +build {}", words.join(" ")));
    Ok(lines.collect())
}

/// The versions a node implies, read as itself and as its negation: the
/// minor version of Go 1, or `None`.
#[derive(Clone, Copy, Default)]
struct Versions {
    plain: Option<u64>,
    negated: Option<u64>,
}

/// The version both of two alternatives imply: the lower one, and none
/// if one implies none.
fn either(x: Option<u64>, y: Option<u64>) -> Option<u64> {
    Some(x?.min(y?))
}

/// The version the tag `name` implies: `go1.N` implies N.
fn tag_version(name: &str) -> Option<u64> {
    if name == "go1" {
        return Some(0);
    }
    let (_, minor) = name.split_once("go1.")?;
    // Go reads the number as an `int`, and a negative one implies nothing.
    minor.parse::<i64>().ok()?.try_into().ok()
}

pub fn go_version(expr: &Expr) -> String {
    let mut versions: Vec<Versions> = Vec::with_capacity(expr.nodes.len());
    for &node in &expr.nodes {
        let of = |id| at(&versions, id).unwrap_or_default();
        versions.push(match node {
            Node::Tag(span) => Versions {
                plain: tag_version(expr.tag(span)),
                negated: None,
            },
            Node::Not(x) => Versions {
                plain: of(x).negated,
                negated: of(x).plain,
            },
            Node::And(x, y) => Versions {
                plain: of(x).plain.max(of(y).plain),
                negated: either(of(x).negated, of(y).negated),
            },
            Node::Or(x, y) => Versions {
                plain: either(of(x).plain, of(y).plain),
                negated: of(x).negated.max(of(y).negated),
            },
        });
    }
    match versions.last().and_then(|root| root.plain) {
        None => String::new(),
        Some(0) => "go1".to_owned(),
        Some(minor) => format!("go1.{minor}"),
    }
}
