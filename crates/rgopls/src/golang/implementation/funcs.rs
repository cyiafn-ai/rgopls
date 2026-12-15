//! Implementations by function types: gopls's `implFuncs`.
//!
//! A query on the `func` of a function declaration or literal finds
//! the function types and dynamic calls its type unifies with, and a
//! query on the `func` of a function type or the `(` of a dynamic call
//! finds the functions. Only the package of the query is searched, as
//! in gopls.

use std::collections::HashSet;

use gocheck::{FileInfo, Mode};
use gosyntax::ast::{CallExpr, Decl, Expr, ExprId, Id, Ident, Node, Pos, Tree, unparen};
use gotypes::{ObjKind, Store, TypeId, under};
use protocol::Range;

use super::Refused;
use super::unify::unify;
use crate::golang::File;
use crate::golang::find::inspect;

/// What gopls says of a `(` that is not of a dynamic call.
const NOT_DYNAMIC: &str = "not a dynamic function call";

/// The length of `func`.
const FUNC: usize = 4;

/// What a query on function types looks for, with the type the
/// others must unify with. The type may be unknown, and then nothing
/// unifies with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sought {
    /// The function types and dynamic calls.
    Uses(Option<TypeId>),
    /// The declarations and literals of functions.
    Defs(Option<TypeId>),
}

/// The position `len` bytes after `at`.
fn after(at: Pos, len: usize) -> Pos {
    Pos::at(u32::try_from(at.offset().saturating_add(len)).unwrap_or(u32::MAX))
}

/// Whether the part from `start` up to `end` is in the token at `at`
/// of `len` bytes.
fn in_token(at: Pos, len: usize, (start, end): (Pos, Pos)) -> bool {
    at <= start && end <= after(at, len)
}

/// The name of an object that a function expression uses: x/tools'
/// `UsedIdent`. It looks through an index only where the index is a
/// type: an index of a value names no function either way.
fn used_ident(tree: &Tree, fun: ExprId) -> Option<Id<Ident>> {
    let mut x = unparen(tree, fun);
    if let Expr::Index(index) = x.kind() {
        x = tree.get(index).x;
    } else if let Expr::IndexList(list) = x.kind() {
        x = tree.get(list).x;
    }
    let x = unparen(tree, x);
    if let Expr::Ident(ident) = x.kind() {
        Some(ident)
    } else if let Expr::Selector(selector) = x.kind() {
        Some(tree.get(selector).sel)
    } else {
        None
    }
}

/// The type of the function that `call` calls if it is a dynamic call
/// of a function value: gopls's `dynamicFuncCallType`.
fn dynamic_type(tree: &Tree, info: &FileInfo, store: &Store, call: Id<CallExpr>) -> Option<TypeId> {
    let fun = tree.get(call).fun;
    let typed = info.type_of(fun);
    if typed.is_some_and(|typed| matches!(typed.mode, Mode::TypeExpr | Mode::Builtin)) {
        return None;
    }
    if let Some(ident) = used_ident(tree, fun) {
        let used = info.use_of(ident).and_then(|obj| store.objects.get(obj));
        if used.is_some_and(|object| matches!(object.kind, ObjKind::Func { .. })) {
            return None;
        }
    }
    under(store, typed?.typ)
}

/// The type of the function that the declaration `name` declares.
fn declared_type(info: &FileInfo, store: &Store, name: Id<Ident>) -> Option<TypeId> {
    let obj = info.def(name).and_then(gocheck::Declared::object)?;
    store.objects.get(obj)?.typ
}

/// The type an expression was recorded with.
fn type_of(info: &FileInfo, x: ExprId) -> Option<TypeId> {
    info.type_of(x).map(|typed| typed.typ)
}

/// A file with what the checker found in it.
#[derive(Clone, Copy, Debug)]
pub struct Checked<'a> {
    /// The tree of the file.
    pub tree: &'a Tree,
    /// What the checker found in it.
    pub info: &'a FileInfo,
    /// The types and objects.
    pub store: &'a Store,
}

/// A type that a search looks at, with the token it names.
type Candidate = (Option<TypeId>, Pos, usize);

/// What a query at the node at `at` of `path` looks for, if the part
/// `span` is in its `func` or `(`.
fn sought_at(
    cx: Checked<'_>,
    path: &[Node],
    at: usize,
    span: (Pos, Pos),
) -> Option<Result<Sought, Refused>> {
    let Checked { tree, info, store } = cx;
    let node = *path.get(at)?;
    if let Node::Decl(decl) = node
        && let Decl::Func(decl) = decl.kind()
        && in_token(tree.pos(node), FUNC, span)
    {
        let name = tree.get(decl).name;
        return Some(Ok(Sought::Uses(declared_type(info, store, name))));
    }
    let Node::Expr(x) = node else {
        return None;
    };
    if let Expr::FuncLit(lit) = x.kind()
        && in_token(tree.pos(node), FUNC, span)
    {
        let ty = ExprId::from(tree.get(lit).ty);
        return Some(Ok(Sought::Uses(type_of(info, ty))));
    }
    if let Expr::FuncType(ty) = x.kind() {
        let func = tree.get(ty).func_pos;
        let parent = at.checked_sub(1).and_then(|parent| path.get(parent));
        let beneath = parent.is_some_and(|&parent| defines(tree, parent) == Some(x));
        return (func.is_valid() && in_token(func, FUNC, span) && !beneath)
            .then(|| Ok(Sought::Defs(type_of(info, x))));
    }
    let Expr::Call(call) = x.kind() else {
        return None;
    };
    if !in_token(tree.get(call).lparen, 1, span) {
        return None;
    }
    let typ = dynamic_type(tree, info, store, call);
    Some(
        typ.ok_or_else(|| Refused::Said(NOT_DYNAMIC.to_owned()))
            .map(|typ| Sought::Defs(Some(typ))),
    )
}

/// What a query at `path` looks for by function types, if it is such
/// a query.
///
/// `path` is the nodes from the file down to the one that holds the
/// part `span`. The query is about the innermost declaration,
/// literal, function type or call whose `func` or `(` holds the part.
///
/// # Errors
///
/// gopls's for a `(` of a call that is not dynamic.
#[must_use]
pub fn sought(cx: Checked<'_>, path: &[Node], span: (Pos, Pos)) -> Option<Result<Sought, Refused>> {
    (0..path.len())
        .rev()
        .find_map(|at| sought_at(cx, path, at, span))
}

/// The function type of `node` if it is a function declaration or
/// literal.
fn defines(tree: &Tree, node: Node) -> Option<ExprId> {
    if let Node::Decl(decl) = node
        && let Decl::Func(decl) = decl.kind()
    {
        return Some(ExprId::from(tree.get(decl).ty));
    }
    if let Node::Expr(x) = node
        && let Expr::FuncLit(lit) = x.kind()
    {
        return Some(ExprId::from(tree.get(lit).ty));
    }
    None
}

/// The type and the token of `node` that a search for `sought` looks
/// at, if it is a node of the kind it looks for. `defined` holds the
/// function types of the declarations and literals seen so far.
fn candidate(
    cx: Checked<'_>,
    sought: Sought,
    node: Node,
    defined: &HashSet<ExprId>,
) -> Option<Candidate> {
    let Checked { tree, info, store } = cx;
    match (sought, node) {
        (Sought::Uses(_), Node::Expr(x)) => {
            if let Expr::Call(call) = x.kind() {
                let typ = dynamic_type(tree, info, store, call);
                return Some((typ, tree.get(call).lparen, 1));
            }
            let Expr::FuncType(ty) = x.kind() else {
                return None;
            };
            (!defined.contains(&x)).then(|| (type_of(info, x), tree.get(ty).func_pos, FUNC))
        }
        (Sought::Defs(_), Node::Decl(decl)) => {
            let Decl::Func(decl) = decl.kind() else {
                return None;
            };
            Some((
                declared_type(info, store, tree.get(decl).name),
                tree.pos(node),
                FUNC,
            ))
        }
        (Sought::Defs(_), Node::Expr(x)) => {
            matches!(x.kind(), Expr::FuncLit(_)).then(|| (type_of(info, x), tree.pos(node), FUNC))
        }
        (Sought::Uses(_) | Sought::Defs(_), _) => None,
    }
}

/// The ranges in `file` of what `sought` looks for: gopls's
/// `funcUses` and `funcDefs` for one file.
///
/// # Errors
///
/// [`Refused::Odd`] for a place that gopls cannot name either.
pub fn search(
    file: &File,
    info: &FileInfo,
    store: &Store,
    sought: Sought,
) -> Result<Vec<Range>, Refused> {
    let tree = file.tree();
    let cx = Checked { tree, info, store };
    let (Sought::Uses(wanted) | Sought::Defs(wanted)) = sought;
    let mut found = Vec::new();
    let mut defined = HashSet::new();
    let mut odd = false;
    inspect(tree, Node::File, |node| {
        if let Some(ty) = defines(tree, node) {
            defined.insert(ty);
        }
        let Some((typ, at, len)) = candidate(cx, sought, node, &defined) else {
            return true;
        };
        if wanted
            .zip(typ)
            .is_some_and(|(wanted, typ)| unify(store, wanted, typ))
        {
            match file.range(at, after(at, len)).filter(|_| at.is_valid()) {
                Some(range) => found.push(range),
                None => odd = true,
            }
        }
        true
    });
    if odd {
        return Err(Refused::Odd);
    }
    Ok(found)
}
