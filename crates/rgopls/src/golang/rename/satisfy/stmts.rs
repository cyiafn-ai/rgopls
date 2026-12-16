//! The declarations and statements the search reads: x/tools'
//! `Finder.Find`, `valueSpec` and `stmt`.

use gosyntax::ast::{
    AssignStmt, BlockStmt, Decl, Expr, ExprId, GenDecl, Id, List, RangeStmt, Spec, Stmt, StmtId,
    SwitchStmt, TypeSwitchStmt, ValueSpec, unparen,
};
use gosyntax::token::Token;
use gotypes::{Basic, Store, Type, TypeId};

use super::Finder;
use super::types::{terms, tuple_types, under_term};

/// The declarations of the file of `f`: variables and function
/// bodies.
pub(super) fn file(f: &mut Finder<'_, '_>) {
    let tree = f.tree;
    for &decl in tree.list(tree.file().decls) {
        match decl.kind() {
            Decl::Gen(general) => gen_decl(f, tree.get(general)),
            Decl::Func(func) => {
                let func = tree.get(func);
                let Some(body) = func.body else {
                    continue;
                };
                let def = f.info.def(func.name).and_then(gocheck::Declared::object);
                f.sig = def.and_then(|obj| f.store.objects.get(obj)?.typ);
                block(f, body);
                f.sig = None;
            }
            Decl::Bad(_) => {}
        }
    }
}

/// The specs of a declaration of variables; constants are left out.
fn gen_decl(f: &mut Finder<'_, '_>, general: GenDecl) {
    if general.tok != Token::Var {
        return;
    }
    for &spec in f.tree.list(general.specs) {
        if let Spec::Value(spec) = spec.kind() {
            value_spec(f, f.tree.get(spec));
        }
    }
}

/// x/tools' `valueSpec`.
fn value_spec(f: &mut Finder<'_, '_>, spec: ValueSpec) {
    let declared = spec.ty.and_then(|ty| f.recorded(ty));
    let values = f.tree.list(spec.values);
    let names = f.tree.list(spec.names).len();
    if values.len() == names {
        for &value in values {
            let typ = f.expr(value);
            if let Some(declared) = declared {
                f.assign(declared, typ);
            }
        }
    } else if let [value] = values {
        let tuple = f.expr_n(*value);
        for i in 0..names {
            if let Some(declared) = declared {
                f.assign(declared, f.extract(tuple, i));
            }
        }
    }
}

/// The statements of a block.
pub(super) fn block(f: &mut Finder<'_, '_>, block: Id<BlockStmt>) {
    let list = f.tree.get(block).list;
    stmts(f, list);
}

/// Each statement of `list`.
fn stmts(f: &mut Finder<'_, '_>, list: List<StmtId>) {
    for &each in f.tree.list(list) {
        stmt(f, each);
    }
}

/// x/tools' `stmt`.
fn stmt(f: &mut Finder<'_, '_>, stmt_id: StmtId) {
    let tree = f.tree;
    match stmt_id.kind() {
        Stmt::Decl(decl) => {
            if let Decl::Gen(general) = tree.get(decl).decl.kind() {
                gen_decl(f, tree.get(general));
            }
        }
        Stmt::Labeled(labeled) => stmt(f, tree.get(labeled).stmt),
        Stmt::Expr(expr) => {
            f.expr(tree.get(expr).x);
        }
        Stmt::Send(send) => {
            let send = tree.get(send);
            let (chan, value) = (f.expr(send.chan), f.expr(send.value));
            let under = under_term(f.store, chan, |under| matches!(under, Type::Chan(_)));
            if let Some(Type::Chan(chan)) = under.map(|chan| f.store.types.get(chan)) {
                f.assign(chan.elem, value);
            }
        }
        Stmt::IncDec(inc) => {
            f.expr(tree.get(inc).x);
        }
        Stmt::Assign(assign) => assign_stmt(f, tree.get(assign)),
        Stmt::Go(go) => {
            f.expr(tree.get(go).call.into());
        }
        Stmt::Defer(defer) => {
            f.expr(tree.get(defer).call.into());
        }
        Stmt::Return(ret) => return_stmt(f, tree.get(ret).results),
        Stmt::Select(select) => block(f, tree.get(select).body),
        Stmt::Block(inner) => block(f, inner),
        Stmt::If(branch) => {
            let branch = tree.get(branch);
            init(f, branch.init);
            f.expr(branch.cond);
            block(f, branch.body);
            init(f, branch.els);
        }
        Stmt::Switch(switch) => switch_stmt(f, tree.get(switch)),
        Stmt::TypeSwitch(switch) => type_switch(f, tree.get(switch)),
        Stmt::Comm(clause) => {
            let clause = tree.get(clause);
            init(f, clause.comm);
            stmts(f, clause.body);
        }
        Stmt::For(stmt_for) => {
            let stmt_for = tree.get(stmt_for);
            init(f, stmt_for.init);
            if let Some(cond) = stmt_for.cond {
                f.expr(cond);
            }
            init(f, stmt_for.post);
            block(f, stmt_for.body);
        }
        Stmt::Range(range) => range_stmt(f, tree.get(range)),
        Stmt::Bad(_) | Stmt::Empty(_) | Stmt::Branch(_) | Stmt::Case(_) => {}
    }
}

/// A statement that may be there, such as the init of an `if`.
fn init(f: &mut Finder<'_, '_>, part: Option<StmtId>) {
    if let Some(part) = part {
        stmt(f, part);
    }
}

/// `y = x` or `y := x`, and `y op= x`.
fn assign_stmt(f: &mut Finder<'_, '_>, assign: AssignStmt) {
    let (lhs, rhs) = (f.tree.list(assign.lhs), f.tree.list(assign.rhs));
    if assign.tok != Token::Assign && assign.tok != Token::Define {
        for part in lhs.iter().take(1).chain(rhs.iter().take(1)) {
            f.expr(*part);
        }
        return;
    }
    let tuple = (lhs.len() != rhs.len())
        .then(|| rhs.first().map(|&first| f.expr_n(first)))
        .flatten();
    for (i, &left) in lhs.iter().enumerate() {
        let right = match tuple {
            None => rhs
                .get(i)
                .map_or(Basic::Invalid.id(), |&right| f.expr(right)),
            Some(tuple) => f.extract(tuple, i),
        };
        let declared = defined(f, left).and_then(|obj| f.store.objects.get(obj)?.typ);
        let left = declared.unwrap_or_else(|| f.expr(left));
        f.assign(left, right);
    }
}

/// The object that `left`, the left side of `:=` or `=`, defines: a
/// name that is not blank and is new.
fn defined(f: &Finder<'_, '_>, left: ExprId) -> Option<gotypes::ObjId> {
    let Expr::Ident(id) = left.kind() else {
        return None;
    };
    if f.tree.get(id).name(f.src()) == b"_" {
        return None;
    }
    f.info.def(id)?.object()
}

/// x/tools' case of a `return`.
fn return_stmt(f: &mut Finder<'_, '_>, results: List<ExprId>) {
    let results = f.tree.list(results);
    let Some(sig) = f.sig else {
        for &result in results {
            f.expr(result);
        }
        return;
    };
    let formals = signature_results(f, sig);
    if results.len() == formals.len() {
        for (&formal, &result) in formals.iter().zip(results) {
            let typ = f.expr(result);
            f.assign(formal, typ);
        }
    } else if let [result] = results {
        let tuple = f.expr_n(*result);
        for (i, &formal) in formals.iter().enumerate() {
            f.assign(formal, f.extract(tuple, i));
        }
    }
}

/// The result types of the signature `sig`.
fn signature_results(f: &Finder<'_, '_>, sig: TypeId) -> Vec<TypeId> {
    let Type::Signature(at) = f.store.types.get(sig) else {
        return Vec::new();
    };
    tuple_types(f.store, f.store.types.signature(at).results)
}

/// A `switch` with or without a tag: each case is compared with it.
fn switch_stmt(f: &mut Finder<'_, '_>, switch: SwitchStmt) {
    init(f, switch.init);
    let tag = switch
        .tag
        .map_or(Basic::UntypedBool.id(), |tag| f.expr(tag));
    cases(f, switch.body, |f, typ| f.compare(tag, typ));
}

/// Shows `case` the type of each expression of each case clause of
/// `body`, and reads the clause's statements after it.
fn cases<C: FnMut(&mut Finder<'_, '_>, TypeId)>(
    f: &mut Finder<'_, '_>,
    body: Id<BlockStmt>,
    mut case: C,
) {
    for &clause in f.tree.list(f.tree.get(body).list) {
        let Stmt::Case(clause) = clause.kind() else {
            continue;
        };
        let clause = f.tree.get(clause);
        for &cond in f.tree.list(clause.list) {
            let typ = f.recorded(cond).unwrap_or(Basic::Invalid.id());
            case(f, typ);
        }
        stmts(f, clause.body);
    }
}

/// The expression of the guard of a type switch, `assign`: `x.(type)`
/// alone or after `v :=`.
fn guard(f: &Finder<'_, '_>, assign: StmtId) -> Option<ExprId> {
    if let Stmt::Expr(expr) = assign.kind() {
        return Some(f.tree.get(expr).x);
    }
    let Stmt::Assign(assign) = assign.kind() else {
        return None;
    };
    f.tree.list(f.tree.get(assign).rhs).first().copied()
}

/// A type switch: each case but `nil` is asserted from the guard.
fn type_switch(f: &mut Finder<'_, '_>, switch: TypeSwitchStmt) {
    init(f, switch.init);
    let asserted = guard(f, switch.assign).and_then(|guard| {
        let Expr::TypeAssert(assert) = unparen(f.tree, guard).kind() else {
            return None;
        };
        Some(f.tree.get(assert).x)
    });
    let iface = asserted.map(|x| f.expr(x));
    cases(f, switch.body, |f, case| {
        if case != Basic::UntypedNil.id()
            && let Some(iface) = iface
        {
            f.type_assert(iface, case);
        }
    });
}

/// A `range`: with `=`, the key and value of the ranged type go to
/// the key and value.
fn range_stmt(f: &mut Finder<'_, '_>, range: RangeStmt) {
    let x = f.expr(range.x);
    if range.tok == Token::Assign {
        if let Some(key) = range.key {
            let key = f.expr(key);
            for typ in range_keys(f, x) {
                f.assign(key, typ);
            }
        }
        if let Some(value) = range.value {
            let value = f.expr(value);
            for elem in range_values(f, x) {
                f.assign(value, elem);
            }
        }
    }
    block(f, range.body);
}

/// The types of the keys that ranging over `x` gives, of each term
/// that is a channel or a map.
fn range_keys(f: &Finder<'_, '_>, x: TypeId) -> Vec<TypeId> {
    let store = f.store;
    let key = |term| {
        let under = underlying(store, term)?;
        if let Type::Chan(chan) = under {
            return Some(chan.elem);
        }
        let Type::Map(map) = under else {
            return None;
        };
        Some(map.key)
    };
    terms(store, x).into_iter().filter_map(key).collect()
}

/// The underlying type of `typ`, if it has one.
fn underlying(store: &Store, typ: TypeId) -> Option<Type> {
    Some(store.types.get(gotypes::under(store, typ)?))
}

/// The element type of the array under `typ`, if it is one.
fn array_elem(store: &Store, typ: TypeId) -> Option<TypeId> {
    let Type::Array(array) = underlying(store, typ)? else {
        return None;
    };
    Some(array.elem)
}

/// The types of the values that ranging over `x` gives, of each term
/// that has some other than runes.
fn range_values(f: &Finder<'_, '_>, x: TypeId) -> Vec<TypeId> {
    let store = f.store;
    let values = |term| -> Vec<TypeId> {
        let Some(under) = underlying(store, term) else {
            return Vec::new();
        };
        if let Type::Pointer(elem) = under {
            let arrays = terms(store, elem).into_iter();
            return arrays
                .filter_map(|inner| array_elem(store, inner))
                .collect();
        }
        if let Type::Array(array) = under {
            return vec![array.elem];
        }
        if let Type::Map(map) = under {
            return vec![map.elem];
        }
        if let Type::Slice(elem) = under {
            return vec![elem];
        }
        Vec::new()
    };
    terms(store, x).into_iter().flat_map(values).collect()
}
