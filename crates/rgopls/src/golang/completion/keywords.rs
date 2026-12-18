//! The keywords that fit the place: gopls's `keywords.go`.

use std::collections::HashSet;

use gosyntax::ast::{Decl, Expr, FuncDecl, FuncType, Id, Node, Pos, Spec, Stmt, StmtId, Tree};

use super::deep::{HIGH_SCORE, STD_SCORE};
use super::{Completer, Item, Kind};

/// Adds the keywords that fit the place: gopls's
/// `addKeywordCompletions`.
pub(super) fn keywords(c: &mut Completer<'_>) {
    let tree = c.tree();
    let mut seen = HashSet::new();
    let second = c.path.get(1).copied();
    if c.inference.type_name.wanted && c.inference.obj_type.is_none() {
        type_keywords(c, &mut seen, second);
    }
    if c.path.len() == 1 || second == Some(Node::File) {
        keyword_items(
            c,
            &mut seen,
            STD_SCORE,
            &["type", "const", "var", "func", "import"],
        );
        return;
    }
    if !matches!(c.path.first(), Some(Node::Expr(x)) if matches!(x.kind(), Expr::Ident(_))) {
        return;
    }
    if let Some(&Node::Stmt(stmt)) = c.path.get(2)
        && let Stmt::For(id) = stmt.kind()
        && let Some(init) = tree.get(id).init
        && tree.pos(Node::Stmt(init)) <= c.pos
        && c.pos <= tree.end(Node::Stmt(init))
    {
        keyword_items(c, &mut seen, STD_SCORE, &["range"]);
    }
    if !starts_statement(c, second) {
        return;
    }
    let path: Vec<Node> = c.path.get(1..).unwrap_or_default().to_vec();
    for (i, &node) in path.iter().enumerate() {
        if let Node::Stmt(stmt) = node {
            keywords_in(c, &mut seen, &path, i, stmt);
        } else if let Node::Decl(decl) = node
            && let Decl::Func(id) = decl.kind()
        {
            func_keywords(c, &mut seen, id);
        }
    }
}

/// Adds the keywords that start a type where a type name is wanted.
fn type_keywords(c: &mut Completer<'_>, seen: &mut HashSet<&'static str>, second: Option<Node>) {
    let named = matches!(second, Some(Node::Spec(spec)) if matches!(spec.kind(), Spec::Type(_)));
    let (shapes, others) = if named {
        (HIGH_SCORE, STD_SCORE)
    } else {
        (STD_SCORE, HIGH_SCORE)
    };
    keyword_items(c, seen, shapes, &["struct", "interface"]);
    keyword_items(c, seen, others, &["func", "chan", "map"]);
}

/// Whether the node `second` of the path, around the name at the
/// place, is where a statement may start: a block, an expression
/// statement, or a case clause after its colon.
fn starts_statement(c: &Completer<'_>, second: Option<Node>) -> bool {
    let tree = c.tree();
    let Some(Node::Stmt(stmt)) = second else {
        return false;
    };
    let colon = if let Stmt::Comm(id) = stmt.kind() {
        tree.get(id).colon
    } else if let Stmt::Case(id) = stmt.kind() {
        tree.get(id).colon
    } else {
        return matches!(stmt.kind(), Stmt::Block(_) | Stmt::Expr(_));
    };
    colon.is_valid() && c.pos > colon
}

/// Adds the keywords that the body of the function `id` allows.
fn func_keywords(c: &mut Completer<'_>, seen: &mut HashSet<&'static str>, id: Id<FuncDecl>) {
    let tree = c.tree();
    let func = tree.get(id);
    let Some(body) = func.body else {
        return;
    };
    if c.pos <= tree.get(body).lbrace {
        return;
    }
    let ret = if needs_value(tree, c.src(), func.ty) {
        "return "
    } else {
        "return"
    };
    keyword_items(
        c,
        seen,
        STD_SCORE,
        &[
            "defer", ret, "for", "go", "switch", "select", "if", "else", "var", "const", "goto",
            "type",
        ],
    );
}

/// Adds the keywords that the statement `stmt`, at `i` in `path`,
/// allows below it.
fn keywords_in(
    c: &mut Completer<'_>,
    seen: &mut HashSet<&'static str>,
    path: &[Node],
    i: usize,
    stmt: StmtId,
) {
    let tree = c.tree();
    let kind = stmt.kind();
    if let Some(colon) = clause_colon(tree, stmt) {
        if c.pos > colon {
            keyword_items(c, seen, STD_SCORE, clause_words(path, i, stmt));
        }
    } else if matches!(
        kind,
        Stmt::TypeSwitch(_) | Stmt::Select(_) | Stmt::Switch(_)
    ) {
        if !has_default(tree, stmt) {
            keyword_items(c, seen, HIGH_SCORE, &["case", "default"]);
        }
    } else if matches!(kind, Stmt::For(_) | Stmt::Range(_)) {
        keyword_items(c, seen, STD_SCORE, &["break", "continue"]);
    }
}

/// The keywords a case clause `stmt`, at `i` in `path`, allows after
/// its colon: `fallthrough` too in an expression switch.
fn clause_words(path: &[Node], i: usize, stmt: StmtId) -> &'static [&'static str] {
    let in_switch = matches!(stmt.kind(), Stmt::Case(_))
        && matches!(path.get(i + 2), Some(Node::Stmt(s)) if matches!(s.kind(), Stmt::Switch(_)));
    if in_switch {
        &["break", "fallthrough"]
    } else {
        &["break"]
    }
}

/// The colon of `stmt`, where it is a case clause of a switch or a
/// select.
fn clause_colon(tree: &Tree, stmt: StmtId) -> Option<Pos> {
    if let Stmt::Case(id) = stmt.kind() {
        Some(tree.get(id).colon)
    } else if let Stmt::Comm(id) = stmt.kind() {
        Some(tree.get(id).colon)
    } else {
        None
    }
}

/// Adds the keywords `keywords` that the prefix matches and that
/// are not in `seen` yet: gopls's `addKeywordItems`.
pub(super) fn keyword_items(
    c: &mut Completer<'_>,
    seen: &mut HashSet<&'static str>,
    score: f64,
    keywords: &[&'static str],
) {
    for &keyword in keywords {
        if !seen.insert(keyword) {
            continue;
        }
        let matched = c.matcher.score(keyword);
        if matched > 0.0 {
            let score = score * f64::from(matched);
            let item = Item::plain(keyword.to_owned(), keyword.to_owned(), Kind::Keyword, score);
            c.items.push(item);
        }
    }
}

/// Whether a `return` in a function of type `func` needs a value: its
/// results have no names but `_`.
fn needs_value(tree: &Tree, src: &[u8], func: Id<FuncType>) -> bool {
    let Some(results) = tree.get(func).results else {
        return false;
    };
    let fields = tree.list(tree.get(results).list);
    if fields.is_empty() {
        return false;
    }
    fields.iter().all(|&field| {
        tree.list(field.names)
            .iter()
            .all(|&name| tree.get(name).name(src) == b"_")
    })
}

/// Whether the switch or select `stmt` has a `default` case clause:
/// gopls's `hasDefaultClause`, which looks at case clauses alone.
fn has_default(tree: &Tree, stmt: StmtId) -> bool {
    let body = if let Stmt::Switch(id) = stmt.kind() {
        tree.get(id).body
    } else if let Stmt::TypeSwitch(id) = stmt.kind() {
        tree.get(id).body
    } else if let Stmt::Select(id) = stmt.kind() {
        tree.get(id).body
    } else {
        return false;
    };
    tree.list(tree.get(body).list).iter().any(|&clause| {
        matches!(clause.kind(), Stmt::Case(id) if tree.list(tree.get(id).list).is_empty())
    })
}
