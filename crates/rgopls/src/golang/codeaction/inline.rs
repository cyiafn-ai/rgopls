//! When the producers of inlining apply: gopls's `enclosingStaticCall`
//! and `canInlineVariable`.

use gocheck::Declared;
use gocheck::Mode;
use gosyntax::ast::{Expr, ExprId, Id, Ident, Node, Spec, Stmt, Tree, unparen};
use gosyntax::literal::quote;
use gotypes::{ObjId, ObjKind, Type, VarKind, is_interface};

use super::super::enclosing;
use super::super::find::inspect;
use super::super::objects::switched;
use super::assigned::assigned;
use super::{Action, Ask, Typed, Unbuilt, fix, func_decl};

/// The identifier that names what `fun` calls, through type arguments:
/// x/tools' `typesinternal.UsedIdent`.
fn used_ident(ask: &Ask<'_>, typed: Typed<'_>, fun: ExprId) -> Option<Id<Ident>> {
    let tree = ask.file.tree();
    let mut fun = unparen(tree, fun);
    if let Expr::Index(index) = fun.kind() {
        let index = tree.get(index);
        let found = typed.info.type_of(index.index);
        if found.is_some_and(|found| found.mode == Mode::TypeExpr) {
            fun = index.x;
        }
    } else if let Expr::IndexList(list) = fun.kind() {
        fun = tree.get(list).x;
    }
    let fun = unparen(tree, fun);
    if let Expr::Selector(selector) = fun.kind() {
        return Some(tree.get(selector).sel);
    }
    let Expr::Ident(id) = fun.kind() else {
        return None;
    };
    Some(id)
}

/// The name of the function a call statically calls, if it is no
/// method of an interface: x/tools' `typeutil.StaticCallee`.
fn static_callee(ask: &Ask<'_>, typed: Typed<'_>, fun: ExprId) -> Option<String> {
    let store = typed.store;
    let used = typed.info.use_of(used_ident(ask, typed, fun)?)?;
    let object = store.objects.get(used)?;
    let ObjKind::Func { .. } = object.kind else {
        return None;
    };
    let Some(Type::Signature(sig)) = object.typ.map(|typ| store.types.get(typ)) else {
        return None;
    };
    let recv = store.types.signature(sig).recv;
    let recv = recv.and_then(|recv| store.objects.get(recv)?.typ);
    if recv.is_some_and(|recv| is_interface(store, recv)) {
        return None;
    }
    Some(store.names.get(object.name).to_owned())
}

/// "Inline call to F", for a selection in a call of the function `F`
/// whose parenthesis is on the line the selection starts on: gopls's
/// `enclosingStaticCall`. Nothing for an empty selection the editor
/// asks about by itself.
pub(super) fn call(ask: &Ask<'_>, typed: Typed<'_>) -> Vec<Action> {
    if ask.automatic && ask.range.start == ask.range.end {
        return Vec::new();
    }
    let (file, (start, end)) = (ask.file, ask.span);
    let tree = file.tree();
    let path = enclosing::path(tree, file.src(), start, end).nodes;
    let mut call = None;
    for &node in &path {
        let Node::Expr(x) = node else {
            continue;
        };
        if let Expr::FuncLit(_) = x.kind() {
            break;
        }
        if let Expr::Call(found) = x.kind() {
            call = Some(found);
            break;
        }
    }
    let Some(call) = call else {
        return Vec::new();
    };
    let call = tree.get(call);
    if file.line(call.lparen) != file.line(start) {
        return Vec::new();
    }
    let Some(name) = static_callee(ask, typed, call.fun) else {
        return Vec::new();
    };
    let title = format!("Inline call to {name}");
    vec![fix("refactor.inline.call", &title, "inline_call")]
}

/// Whether the local variable `var`, declared at `decl`, is never
/// assigned and never has its address taken in the function that
/// declares it, or the file.
fn unchanged(ask: &Ask<'_>, typed: Typed<'_>, var: ObjId, decl: &[Node]) -> Result<bool, Unbuilt> {
    let tree = ask.file.tree();
    let function = |node: &&Node| {
        func_decl(**node).is_some()
            || matches!(node, Node::Expr(x) if matches!(x.kind(), Expr::FuncLit(_)))
    };
    let root = decl
        .iter()
        .rev()
        .find(function)
        .copied()
        .unwrap_or(Node::File);
    let mut uses = Vec::new();
    inspect(tree, root, |node| {
        if let Node::Expr(x) = node
            && let Expr::Ident(id) = x.kind()
            && typed.info.use_of(id) == Some(var)
        {
            uses.push(node);
        }
        true
    });
    for one in uses {
        if assigned(tree, typed, &ask.ancestors(one))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The identifier at the place of `var`: the one that declares it, or
/// for the variable of a clause of a type switch, the name in the
/// switch's guard.
fn declaring(tree: &Tree, typed: Typed<'_>, var: ObjId) -> Option<Id<Ident>> {
    let declares = |&one: &Id<Ident>| typed.info.def(one).and_then(Declared::object) == Some(var);
    if let Some(found) = tree.ids::<Ident>().find(declares) {
        return Some(found);
    }
    let mut found = None;
    inspect(tree, Node::File, |node| {
        if let Node::Stmt(stmt) = node
            && let Some(switch) = switched(tree, stmt)
            && let Stmt::Block(body) = switch.body.kind()
        {
            let clauses = tree.list(tree.get(body).list);
            if clauses
                .iter()
                .any(|&clause| typed.info.clause_var(clause) == Some(var))
            {
                found = Some(switch.name);
            }
        }
        found.is_none()
    });
    found
}

/// Whether the declaration at the end of `decl` gives each of its
/// names a value: `var v = x` or `v := x` with as many values as
/// names.
fn initialized(tree: &Tree, decl: &[Node]) -> bool {
    let (Some(&Node::Expr(name)), Some(&parent)) = (
        decl.last(),
        decl.len().checked_sub(2).and_then(|at| decl.get(at)),
    ) else {
        return false;
    };
    if let Node::Spec(spec) = parent
        && let Spec::Value(spec) = spec.kind()
        && let Expr::Ident(id) = name.kind()
    {
        let spec = tree.get(spec);
        return tree.list(spec.names).contains(&id) && spec.names.len() == spec.values.len();
    }
    if let Node::Stmt(stmt) = parent
        && let Stmt::Assign(assign) = stmt.kind()
    {
        let assign = tree.get(assign);
        return tree.list(assign.lhs).contains(&name) && assign.lhs.len() == assign.rhs.len();
    }
    false
}

/// "Inline variable "v"", for a selection of a use of the local
/// variable `v` that its function never assigns again or takes the
/// address of, declared with a value: gopls's `canInlineVariable`.
///
/// # Errors
///
/// [`Unbuilt`] where that needs the fields a method of an embedded
/// field is reached through.
pub(super) fn variable(ask: &Ask<'_>, typed: Typed<'_>) -> Result<Vec<Action>, Unbuilt> {
    let tree = ask.file.tree();
    let path = ask.path();
    let Some(&Node::Expr(x)) = path.last() else {
        return Ok(Vec::new());
    };
    let Expr::Ident(id) = x.kind() else {
        return Ok(Vec::new());
    };
    if assigned(tree, typed, &path)? {
        return Ok(Vec::new());
    }
    let Some(var) = typed.info.use_of(id) else {
        return Ok(Vec::new());
    };
    let local = typed.store.objects.get(var).is_some_and(|object| {
        matches!(
            object.kind,
            ObjKind::Var {
                kind: VarKind::Local,
                ..
            }
        )
    });
    let Some(name) = declaring(tree, typed, var).filter(|_| local) else {
        return Ok(Vec::new());
    };
    let decl = ask.ancestors(Node::Expr(name.into()));
    if !unchanged(ask, typed, var, &decl)? || !initialized(tree, &decl) {
        return Ok(Vec::new());
    }
    let written = String::from_utf8_lossy(tree.get(id).name(ask.file.src())).into_owned();
    let title = format!("Inline variable {}", quote(&written));
    Ok(vec![fix(
        "refactor.inline.variable",
        &title,
        "inline_variable",
    )])
}
