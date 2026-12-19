//! The objects at a place of a checked file: gopls's `objectsAt`,
//! which its answers about a place start from.

use gocheck::{Declared, FileInfo};
use gosyntax::ast::{Decl, Expr, ExprId, Id, Ident, ImportSpec, Node, Spec, Stmt, StmtId, Tree};
use gosyntax::literal::quote;
use gotypes::{ObjId, ObjKind, Object, ScopeId, Store, Type, TypeId, VarKind, unalias};

use super::File;

/// Something with the identifier that names it.
type Named<T> = (T, Id<Ident>);

/// The object an identifier declares or refers to: Go's
/// `Info.ObjectOf`.
#[must_use]
pub fn object_of(info: &FileInfo, id: Id<Ident>) -> Option<ObjId> {
    let declared = info.def(id).and_then(Declared::object);
    declared.or_else(|| info.use_of(id))
}

/// The type of the expression `x`: Go's `Info.TypeOf`, which takes the
/// recorded type, else the type of the object of a name.
#[must_use]
pub fn type_of(info: &FileInfo, store: &Store, x: ExprId) -> Option<TypeId> {
    if let Some(typed) = info.type_of(x) {
        return Some(typed.typ);
    }
    let Expr::Ident(id) = x.kind() else {
        return None;
    };
    store.objects.get(object_of(info, id)?)?.typ
}

/// The name `v` of the type switch `stmt` when it is written
/// `switch v := x.(type)`, and the body of the switch.
fn switched_name(tree: &Tree, stmt: StmtId) -> Option<Named<StmtId>> {
    switched(tree, stmt).map(|switch| (switch.body, switch.name))
}

/// A type switch written `switch v := x.(type)`.
#[derive(Clone, Copy, Debug)]
pub struct Switched {
    /// Its body.
    pub body: StmtId,
    /// The name `v`.
    pub name: Id<Ident>,
    /// The operand `x`.
    pub x: ExprId,
}

/// The type switch `stmt` when it is written `switch v := x.(type)`.
#[must_use]
pub fn switched(tree: &Tree, stmt: StmtId) -> Option<Switched> {
    let Stmt::TypeSwitch(switch) = stmt.kind() else {
        return None;
    };
    let switch = tree.get(switch);
    let Stmt::Assign(assign) = switch.assign.kind() else {
        return None;
    };
    let assign = tree.get(assign);
    let (&[lhs], &[rhs]) = (tree.list(assign.lhs), tree.list(assign.rhs)) else {
        return None;
    };
    let (Expr::Ident(name), Expr::TypeAssert(assert)) = (lhs.kind(), rhs.kind()) else {
        return None;
    };
    Some(Switched {
        body: switch.body.into(),
        name,
        x: tree.get(assert).x,
    })
}

/// The innermost type switch among `around`.
fn innermost_switch(around: &[Node]) -> Option<StmtId> {
    around.iter().rev().find_map(|&node| {
        let Node::Stmt(stmt) = node else {
            return None;
        };
        matches!(stmt.kind(), Stmt::TypeSwitch(_)).then_some(stmt)
    })
}

/// The type gopls's `typeSwitchVars` gives the name `id` in the
/// innermost type switch among `around`, if it knows one.
///
/// For a switch written `switch v := x.(type)` that is the type of `x`
/// for `v` itself, and the type of the variable of a clause for a use
/// of it.
#[must_use]
pub fn switch_type(
    (tree, store): (&Tree, &Store),
    info: &FileInfo,
    around: &[Node],
    id: Id<Ident>,
) -> Option<TypeId> {
    let Switched { body, name, x } = switched(tree, innermost_switch(around)?)?;
    let mut found = (name == id)
        .then(|| info.type_of(x).map(|typed| typed.typ))
        .flatten();
    let Stmt::Block(body) = body.kind() else {
        return found;
    };
    let used = info.use_of(id);
    for &clause in tree.list(tree.get(body).list) {
        if let Some(var) = info.clause_var(clause)
            && used == Some(var)
        {
            found = store.objects.get(var).and_then(|object| object.typ);
        }
    }
    found
}

/// The name `v` of the innermost type switch among `around` when it
/// is written `switch v := x.(type)`, and the variables its clauses
/// declare for `v`, in the order of the clauses.
fn switch_vars(tree: &Tree, info: &FileInfo, around: &[Node]) -> Option<Named<Vec<ObjId>>> {
    let (body, name) = switched_name(tree, innermost_switch(around)?)?;
    let Stmt::Block(body) = body.kind() else {
        return None;
    };
    let clauses = tree.list(tree.get(body).list).iter();
    let vars = clauses.filter_map(|&clause| info.clause_var(clause));
    Some((vars.collect(), name))
}

/// The identifier that the innermost node `path` ends with stands
/// for: itself, or the operand of the `*` of `*T` or `*p`.
fn named(tree: &Tree, path: &[Node]) -> Option<Id<Ident>> {
    let Some(&Node::Expr(x)) = path.last() else {
        return None;
    };
    let operand = if let Expr::Star(star) = x.kind() {
        tree.get(star).x
    } else {
        x
    };
    let Expr::Ident(id) = operand.kind() else {
        return None;
    };
    Some(id)
}

/// Why a place names no object: the errors of gopls's `objectsAt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The innermost node is no identifier.
    Ident,
    /// The identifier means no object.
    Object(Id<Ident>),
    /// The import declares no package name.
    Import(Id<ImportSpec>),
}

impl Missing {
    /// gopls's words for a place of `file` that names no object.
    #[must_use]
    pub fn words(self, file: &File) -> String {
        let tree = file.tree();
        match self {
            Self::Ident => "no identifier found".to_owned(),
            Self::Object(id) => {
                let name = String::from_utf8_lossy(tree.get(id).name(file.src()));
                format!("no object found for {}", quote(&name))
            }
            Self::Import(spec) => {
                let written = tree.get(tree.get(spec).path).value(file.src());
                let path = gosyntax::literal::unquote_bytes(&written).unwrap_or_default();
                let path = String::from_utf8_lossy(&path);
                format!("no object found for import {path}")
            }
        }
    }
}

/// The import whose path the innermost node `path` ends with is.
fn import_of(tree: &Tree, path: &[Node]) -> Option<Id<ImportSpec>> {
    let [.., Node::Spec(around), Node::Expr(x)] = path else {
        return None;
    };
    let Spec::Import(spec) = around.kind() else {
        return None;
    };
    (ExprId::from(tree.get(spec).path) == *x).then_some(spec)
}

/// Objects at a place, and the node that names them there.
pub type Found = (Vec<ObjId>, Node);

/// The objects at the innermost node `path` ends with, and the node
/// that names them there: gopls's `objectsAt`.
///
/// The path of an import stands for the package name the import
/// declares, named there by the name of the import, or else by the
/// whole import. The `*` of `*T` or
/// `*p` stands for its operand. The name
/// of a type switch `switch v := x.(type)`, and a name that means
/// the variable of one of its clauses, stand for the variables of
/// all its clauses. Any other identifier stands for its one object.
///
/// # Errors
///
/// Why the place names no object.
pub fn at(tree: &Tree, info: &FileInfo, path: &[Node]) -> Result<Found, Missing> {
    if let Some(spec) = import_of(tree, path) {
        let declared = info.import(spec).ok_or(Missing::Import(spec))?;
        let node = tree
            .get(spec)
            .name
            .map_or_else(|| Node::Spec(spec.into()), |name| Node::Expr(name.into()));
        return Ok((vec![declared], node));
    }
    let id = named(tree, path).ok_or(Missing::Ident)?;
    let node = Node::Expr(id.into());
    if let Some((vars, name)) = switch_vars(tree, info, path)
        && !vars.is_empty()
        && (name == id || info.use_of(id).is_some_and(|used| vars.contains(&used)))
    {
        return Ok((vars, node));
    }
    let object = object_of(info, id).ok_or(Missing::Object(id))?;
    Ok((vec![object], node))
}

/// gopls's name for the kind of `object`: `objectKind`.
pub fn kind(store: &Store, object: &Object) -> &'static str {
    match object.kind {
        ObjKind::PkgName { .. } => "imported package name",
        ObjKind::TypeName => "type",
        ObjKind::Var {
            kind: VarKind::Field,
            ..
        } => "field",
        ObjKind::Var { .. } => "var",
        ObjKind::Func { .. } if is_method(store, object) => "method",
        ObjKind::Func { .. } => "func",
        ObjKind::Const(_) => "const",
        ObjKind::Label { .. } => "label",
        ObjKind::Builtin(_) => "builtin",
        ObjKind::Nil => "nil",
    }
}

/// How far the positions of the file that `info` is of stand in the
/// row of positions of `store`: where the scope of the file starts,
/// which is its first byte. Nothing for a file without a scope.
#[must_use]
pub fn shift(info: &FileInfo, store: &Store) -> Option<u32> {
    let start = store.scopes.get(info.scope()?)?.pos();
    u32::try_from(start.offset())
        .ok()
        .filter(|_| start.is_valid())
}

/// Whether `object` is a function with a receiver.
pub fn is_method(store: &Store, object: &Object) -> bool {
    let Some(Type::Signature(at)) = object.typ.map(|typ| store.types.get(typ)) else {
        return false;
    };
    matches!(object.kind, ObjKind::Func { .. }) && store.types.signature(at).recv.is_some()
}

/// Whether `object` is of the scope of its package.
pub fn package_level(store: &Store, object: &Object) -> bool {
    let scope = object.pkg.and_then(|pkg| store.packages.get(pkg));
    scope.is_some_and(|pkg| object.parent == Some(pkg.scope))
}

/// Whether the receiver of the method `func` is a pointer, and the
/// defined type it names: x/tools' `typesinternal.RecvBase`.
///
/// An instance gives its origin. Nothing for a function, or a receiver
/// that names no defined type.
#[must_use]
pub fn recv_base(store: &Store, func: ObjId) -> Option<(bool, gotypes::NamedRef)> {
    let Type::Signature(sig) = store.types.get(store.objects.get(func)?.typ?) else {
        return None;
    };
    let recv = store.objects.get(store.types.signature(sig).recv?)?.typ?;
    let mut base = unalias(store, recv);
    let pointer = if let Type::Pointer(elem) = store.types.get(base) {
        base = unalias(store, elem);
        true
    } else {
        false
    };
    let Type::Named(at) = store.types.get(base) else {
        return None;
    };
    let named = store.types.named_at(at)?;
    let orig = named
        .inst
        .and_then(|inst| store.instances.get(inst))
        .map(|instance| instance.orig);
    match orig.map(|orig| store.types.get(orig)) {
        Some(Type::Named(origin)) => Some((pointer, origin)),
        _ => Some((pointer, at)),
    }
}

/// The scope of `node`, as Go's `Info.Scopes` has it: a function
/// declaration and a function literal have that of their type, and the
/// file has the file scope.
#[must_use]
pub fn scope_of(tree: &Tree, info: &FileInfo, node: Node) -> Option<ScopeId> {
    match node {
        Node::Decl(decl) => match decl.kind() {
            Decl::Func(func) => info.func_scope(tree.get(func).ty),
            Decl::Gen(_) | Decl::Bad(_) => None,
        },
        Node::Expr(x) => {
            if let Expr::FuncLit(lit) = x.kind() {
                info.func_scope(tree.get(lit).ty)
            } else if let Expr::FuncType(func) = x.kind() {
                info.func_scope(func)
            } else {
                None
            }
        }
        Node::Stmt(stmt) => info.stmt_scope(stmt),
        Node::Spec(spec) => match spec.kind() {
            Spec::Type(spec) => info.spec_scope(spec),
            Spec::Import(_) | Spec::Value(_) => None,
        },
        Node::File => info.scope(),
        Node::Field(_) | Node::FieldList(_) | Node::Comment(_) | Node::CommentGroup(_) => None,
    }
}

/// The type `typ` points to, or `typ`: x/tools' `Unpointer`, which does
/// not look through a defined type.
#[must_use]
pub fn unpointer(store: &Store, typ: TypeId) -> TypeId {
    if let Type::Pointer(elem) = store.types.get(unalias(store, typ)) {
        elem
    } else {
        typ
    }
}

/// The element type of `typ` if it is a pointer under its name, and
/// else `typ`: x/tools' `typeparams.Deref`, and the step of
/// `ImplicitFieldSelections`.
#[must_use]
pub fn deref(store: &Store, typ: TypeId) -> TypeId {
    match gotypes::under(store, typ).map(|under| store.types.get(under)) {
        Some(Type::Pointer(elem)) => elem,
        _ => typ,
    }
}
