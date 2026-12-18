//! The tokens of names: gopls's `tokenVisitor.ident`,
//! `appendObjectModifiers`, `appendTypeModifiers`, `isShadowing` and
//! `unkIdent`.

use gocheck::Declared;
use gosyntax::ast::{Decl, Expr, ExprId, Field, Id, Ident, Node, Spec, Stmt};
use gosyntax::token::Token as Tok;
use gotypes::{Basic, Info, ObjId, ObjKind, Store, Type, TypeId, VarKind, lookup_parent, under};

use super::{Kind, Mods, Scan};
use crate::golang::objects::is_method;

/// The kind of the token of `obj` and its modifiers, with those of
/// `mods`: gopls's `appendObjectModifiers`.
pub(super) fn object_kind(store: &Store, obj: ObjId, mods: Mods) -> Option<(Kind, Mods)> {
    let object = store.objects.get(obj)?;
    let mut mods = mods;
    if object.pkg.is_none() {
        mods = mods.with(Mods::DEFAULT_LIBRARY);
    }
    mods = mods.with(object.typ.map_or(Mods::NONE, |typ| type_mods(store, typ)));
    let kind = match object.kind {
        ObjKind::PkgName { .. } => Kind::Namespace,
        ObjKind::Func { .. } if is_method(store, object) => Kind::Method,
        ObjKind::Builtin(_) | ObjKind::Func { .. } => Kind::Function,
        ObjKind::TypeName => {
            let unaliased = object.typ.map(|typ| gotypes::unalias(store, typ));
            if unaliased.is_some_and(|typ| matches!(store.types.get(typ), Type::TypeParam(_))) {
                Kind::TypeParameter
            } else {
                Kind::Type
            }
        }
        ObjKind::Const(_) | ObjKind::Nil => {
            mods = mods.with(Mods::READONLY);
            Kind::Variable
        }
        ObjKind::Var { kind, .. } => match kind {
            VarKind::Package => {
                mods = mods.with(Mods::STATIC);
                Kind::Variable
            }
            VarKind::Recv | VarKind::Param => Kind::Parameter,
            VarKind::Field => Kind::Property,
            VarKind::Local | VarKind::Result => Kind::Variable,
        },
        ObjKind::Label { .. } => Kind::Label,
    };
    Some((kind, mods))
}

/// The modifier of the outermost constructor of the type `typ`:
/// gopls's `appendTypeModifiers`.
fn type_mods(store: &Store, typ: TypeId) -> Mods {
    let unaliased = gotypes::unalias(store, typ);
    if matches!(store.types.get(unaliased), Type::TypeParam(_)) {
        return Mods::NONE;
    }
    let Some(under) = under(store, typ) else {
        return Mods::NONE;
    };
    match store.types.get(under) {
        Type::Interface(_) => Mods::INTERFACE,
        Type::Struct(_) => Mods::STRUCT,
        Type::Signature(_) => Mods::SIGNATURE,
        Type::Pointer(_) => Mods::POINTER,
        Type::Array(_) => Mods::ARRAY,
        Type::Map(_) => Mods::MAP,
        Type::Slice(_) => Mods::SLICE,
        Type::Chan(_) => Mods::CHAN,
        Type::Basic(basic) => basic_mods(basic),
        Type::Tuple(_) | Type::Union(_) | Type::TypeParam(_) | Type::Named(_) | Type::Alias(_) => {
            Mods::NONE
        }
    }
}

/// The modifier of a basic type: its kind for strings, booleans and
/// unsafe pointers, else whether it is a number.
fn basic_mods(basic: Basic) -> Mods {
    let kinds = [
        (Basic::String, Mods::STRING),
        (Basic::Bool, Mods::BOOL),
        (Basic::UnsafePointer, Mods::POINTER),
    ];
    if let Some((_, mods)) = kinds.into_iter().find(|(kind, _)| *kind == basic) {
        mods
    } else if basic.info().any(Info::NUMERIC) {
        Mods::NUMBER
    } else {
        Mods::NONE
    }
}

/// Notes the token of the name `id`: gopls's `tokenVisitor.ident`.
pub(super) fn ident(scan: &mut Scan<'_>, id: Id<Ident>) {
    let (info, store) = (scan.typed.info, scan.typed.store);
    let found = match info.def(id) {
        Some(Declared::Object(obj)) => object_kind(store, obj, Mods::DEFINITION),
        _ => info.use_of(id).map_or_else(
            || unknown(scan, id),
            |obj| object_kind(store, obj, Mods::NONE),
        ),
    };
    let Some((kind, mut mods)) = found else {
        return;
    };
    if shadows(scan, id) {
        mods = mods.with(Mods::SHADOWING);
    }
    let ident = scan.tree().get(id);
    let len = ident.name(scan.file.src()).len();
    scan.token(ident.pos, len, kind, mods);
}

/// Whether the name `id` declares something that hides a
/// declaration of an outer scope: gopls's `isShadowing`.
fn shadows(scan: &Scan<'_>, id: Id<Ident>) -> bool {
    let (info, store) = (scan.typed.info, scan.typed.store);
    let ident = scan.tree().get(id);
    let Some(name) = store
        .names
        .find(&String::from_utf8_lossy(ident.name(scan.file.src())))
    else {
        return false;
    };
    let pos = ident.pos.plus(scan.typed.shift);
    match info.def(id) {
        Some(Declared::Object(obj)) => {
            let parent = store.objects.get(obj).and_then(|object| object.parent);
            let outer = parent.and_then(|parent| store.scopes.get(parent)?.parent());
            let Some(outer) = outer else {
                return false;
            };
            if lookup_parent(store, outer, name, pos).is_none() {
                return false;
            }
            in_func_with_body(scan)
        }
        Some(Declared::Nothing) => switched(scan, id).is_some_and(|scope| {
            info.stmt_scope(scope)
                .is_some_and(|scope| lookup_parent(store, scope, name, pos).is_some())
        }),
        None => false,
    }
}

/// Whether the innermost function type above the top of the stack,
/// if any, is the type of a function with a body.
fn in_func_with_body(scan: &Scan<'_>) -> bool {
    let found = scan
        .stack
        .iter()
        .rposition(|node| matches!(node, Node::Expr(x) if matches!(x.kind(), Expr::FuncType(_))));
    let Some(at) = found else {
        return true;
    };
    let above = at.checked_sub(1).and_then(|above| scan.stack.get(above));
    match above {
        Some(Node::Decl(decl)) => matches!(decl.kind(), Decl::Func(_)),
        Some(Node::Expr(x)) => matches!(x.kind(), Expr::FuncLit(_)),
        _ => false,
    }
}

/// The innermost type switch above the top of the stack, where
/// `id` is the first name of the left side of its `:=`.
fn switched(scan: &Scan<'_>, id: Id<Ident>) -> Option<gosyntax::ast::StmtId> {
    let tree = scan.tree();
    for node in scan.stack.iter().rev() {
        let Node::Stmt(stmt) = node else {
            continue;
        };
        let Stmt::TypeSwitch(switch) = stmt.kind() else {
            continue;
        };
        let Stmt::Assign(assign) = tree.get(switch).assign.kind() else {
            continue;
        };
        let first = tree.list(tree.get(assign).lhs).first();
        let Some(Expr::Ident(first)) = first.map(|first| first.kind()) else {
            continue;
        };
        return (first == id).then_some(*stmt);
    }
    None
}

/// The node `back` places below the top of the stack.
fn below(scan: &Scan<'_>, back: usize) -> Option<Node> {
    let at = scan.stack.len().checked_sub(back + 1)?;
    scan.stack.get(at).copied()
}

/// The kind of the token of the name `id` that declares and uses
/// nothing, by the node above it: gopls's `unkIdent`.
fn unknown(scan: &Scan<'_>, id: Id<Ident>) -> Option<(Kind, Mods)> {
    match below(scan, 1)? {
        Node::Expr(x) => unknown_in_expr(scan, id, x),
        Node::Stmt(stmt) => unknown_in_stmt(scan, id, stmt),
        Node::Spec(spec) => unknown_in_spec(scan, id, spec.kind()),
        Node::Field(field) => Some(unknown_in_field(scan, id, field)),
        Node::Decl(decl) => match decl.kind() {
            Decl::Func(_) => Some((Kind::Function, Mods::DEFINITION)),
            Decl::Bad(_) | Decl::Gen(_) => None,
        },
        Node::FieldList(_) | Node::Comment(_) | Node::CommentGroup(_) | Node::File => None,
    }
}

/// Whether `x` is the name `id`.
fn is_name(x: Option<ExprId>, id: Id<Ident>) -> bool {
    x.map(ExprId::kind) == Some(Expr::Ident(id))
}

/// The kind of an unknown name right below the expression `x`.
fn unknown_in_expr(scan: &Scan<'_>, id: Id<Ident>, x: ExprId) -> Option<(Kind, Mods)> {
    let tree = scan.tree();
    let variable = Some((Kind::Variable, Mods::NONE));
    let typ = Some((Kind::Type, Mods::NONE));
    match x.kind() {
        Expr::Binary(_)
        | Expr::Unary(_)
        | Expr::Paren(_)
        | Expr::Star(_)
        | Expr::Slice(_)
        | Expr::Index(_)
        | Expr::ChanType(_)
        | Expr::KeyValue(_)
        | Expr::IndexList(_) => variable,
        Expr::Ellipsis(_) | Expr::MapType(_) => typ,
        Expr::ArrayType(array) => {
            if is_name(tree.get(array).len, id) {
                variable
            } else {
                typ
            }
        }
        Expr::Call(call) => {
            let called = is_name(Some(tree.get(call).fun), id);
            Some((
                if called {
                    Kind::Function
                } else {
                    Kind::Variable
                },
                Mods::NONE,
            ))
        }
        Expr::TypeAssert(assert) => {
            let assert = tree.get(assert);
            if is_name(Some(assert.x), id) {
                variable
            } else {
                is_name(assert.ty, id).then_some((Kind::Type, Mods::NONE))
            }
        }
        Expr::Selector(selector) => Some(unknown_selected(scan, tree.get(selector).sel == id)),
        Expr::CompositeLit(lit) => {
            if is_name(tree.get(lit).ty, id) {
                typ
            } else {
                variable
            }
        }
        Expr::Bad(_)
        | Expr::Ident(_)
        | Expr::BasicLit(_)
        | Expr::FuncLit(_)
        | Expr::StructType(_)
        | Expr::FuncType(_)
        | Expr::InterfaceType(_) => None,
    }
}

/// The kind of an unknown name right below the field `field`: its
/// type, the name of a method of an interface, or a variable.
fn unknown_in_field(scan: &Scan<'_>, id: Id<Ident>, field: Id<Field>) -> (Kind, Mods) {
    if is_name(Some(scan.tree().get(field).ty), id) {
        return (Kind::Type, Mods::NONE);
    }
    let in_interface = matches!(below(scan, 3), Some(Node::Expr(x)) if matches!(x.kind(), Expr::InterfaceType(_)))
        && matches!(below(scan, 2), Some(Node::FieldList(_)));
    if in_interface && scan.stack.len() > 4 {
        return (Kind::Method, Mods::DEFINITION);
    }
    (Kind::Variable, Mods::NONE)
}

/// The kind of an unknown name that a selector selects from or
/// selects, `sel` for the latter.
fn unknown_selected(scan: &Scan<'_>, sel: bool) -> (Kind, Mods) {
    let called = matches!(below(scan, 2), Some(Node::Expr(x)) if matches!(x.kind(), Expr::Call(call) if Some(scan.tree().get(call).fun) == below(scan, 1).and_then(expr_of)));
    let kind = if called && sel {
        Kind::Function
    } else {
        Kind::Variable
    };
    (kind, Mods::NONE)
}

/// The kind of an unknown name right below the statement `stmt`.
fn unknown_in_stmt(
    scan: &Scan<'_>,
    id: Id<Ident>,
    stmt: gosyntax::ast::StmtId,
) -> Option<(Kind, Mods)> {
    let tree = scan.tree();
    let me = Expr::Ident(id);
    let variable = Some((Kind::Variable, Mods::NONE));
    match stmt.kind() {
        Stmt::IncDec(_)
        | Stmt::Expr(_)
        | Stmt::Return(_)
        | Stmt::Send(_)
        | Stmt::For(_)
        | Stmt::If(_)
        | Stmt::Switch(_)
        // gopls asks whether the statement two above is a type
        // switch by value, which a pointer never is.
        | Stmt::Case(_) => variable,
        Stmt::Assign(assign) => {
            let assign = tree.get(assign);
            let left = tree.list(assign.lhs).iter().any(|x| x.kind() == me);
            let def = left && assign.tok == Tok::Define;
            Some((Kind::Variable, if def { Mods::DEFINITION } else { Mods::NONE }))
        }
        Stmt::Range(range) => {
            let def = tree.get(range).tok == Tok::Define;
            Some((Kind::Variable, if def { Mods::DEFINITION } else { Mods::NONE }))
        }
        Stmt::Labeled(labeled) => {
            (tree.get(labeled).label == id).then_some((Kind::Label, Mods::DEFINITION))
        }
        Stmt::Branch(branch) => {
            (tree.get(branch).label == Some(id)).then_some((Kind::Label, Mods::NONE))
        }
        Stmt::Bad(_)
        | Stmt::Decl(_)
        | Stmt::Empty(_)
        | Stmt::Go(_)
        | Stmt::Defer(_)
        | Stmt::Block(_)
        | Stmt::TypeSwitch(_)
        | Stmt::Comm(_)
        | Stmt::Select(_) => None,
    }
}

/// The kind of an unknown name right below the spec `spec`.
fn unknown_in_spec(scan: &Scan<'_>, id: Id<Ident>, spec: Spec) -> Option<(Kind, Mods)> {
    let tree = scan.tree();
    match spec {
        Spec::Value(spec) => {
            let spec = tree.get(spec);
            if tree.list(spec.names).contains(&id) {
                return Some((Kind::Variable, Mods::DEFINITION));
            }
            let value = tree
                .list(spec.values)
                .iter()
                .any(|x| x.kind() == Expr::Ident(id));
            Some((if value { Kind::Variable } else { Kind::Type }, Mods::NONE))
        }
        Spec::Type(spec) => {
            let typ = tree.get(spec).ty.kind() == Expr::Ident(id);
            Some((Kind::Type, if typ { Mods::NONE } else { Mods::DEFINITION }))
        }
        Spec::Import(_) => None,
    }
}

/// The expression that `node` is, if it is one.
const fn expr_of(node: Node) -> Option<ExprId> {
    if let Node::Expr(x) = node {
        Some(x)
    } else {
        None
    }
}
