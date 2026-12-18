//! gopls's `fillreturns.MatchingIdents`: the names declared before a
//! place, and visible there, whose types fit the types wanted there.

use gosyntax::ast::{Ident, Node, Pos, Stmt};
use gotypes::{
    Basic, Info, ObjKind, Store, Type, TypeId, identical, innermost, lookup_parent, under,
};

use super::super::File;
use super::super::assign::{assignable, is_interface};
use super::Typed;

/// The spans of the assignments around `pos` whose names cannot be
/// its values.
fn assignments(file: &File, pos: Pos) -> Vec<(Pos, Pos)> {
    let tree = file.tree();
    let path = super::super::find::innermost(tree, file.src().len(), pos, pos);
    path.iter()
        .filter(|node| matches!(node, Node::Stmt(stmt) if matches!(stmt.kind(), Stmt::Assign(_))))
        .map(|&node| (tree.pos(node), tree.end(node)))
        .filter(|&(start, end)| pos > start && pos <= end)
        .collect()
}

/// The names for each wanted type, in the order of the file.
pub(super) type Matches = Vec<(TypeId, Vec<String>)>;

/// The names declared in `file` before `pos` that `pos` sees, each
/// under every type of `wanted` it fits: one it has, or else each
/// type it is equivalent to. Names declared in an assignment that
/// holds `pos` are left out, as are type names and `_`.
pub(super) fn matching(file: &File, typed: Typed<'_>, wanted: &[TypeId], pos: Pos) -> Matches {
    let store = typed.store;
    let mut matches: Matches = Vec::new();
    for &typ in wanted {
        if !matches.iter().any(|(have, _)| *have == typ) {
            matches.push((typ, Vec::new()));
        }
    }
    let Ok((file_scope, shift)) = typed.placed() else {
        return matches;
    };
    let at = pos.plus(shift);
    let Some(scope) = innermost(store, file_scope, at) else {
        return matches;
    };
    let tree = file.tree();
    let src = file.src();
    let assigns = assignments(file, pos);
    let ids = tree.ids::<Ident>();
    let mut order: Vec<_> = ids.zip(tree.all::<Ident>()).collect();
    order.sort_by_key(|(_, ident)| ident.pos);
    for (id, ident) in order {
        let end = ident.pos.plus(ident.len);
        if end > pos
            || assigns
                .iter()
                .any(|&(start, stop)| ident.pos >= start && end <= stop)
        {
            continue;
        }
        let Some(obj) = typed.info.def(id).and_then(gocheck::Declared::object) else {
            continue;
        };
        let Some(object) = store.objects.get(obj) else {
            continue;
        };
        if object.kind == ObjKind::TypeName {
            continue;
        }
        // Go gives a package name and a label the invalid type.
        let typ = object.typ.unwrap_or_else(|| Basic::Invalid.id());
        let name = String::from_utf8_lossy(ident.name(src));
        let Some(text) = store.names.find(&name) else {
            continue;
        };
        if lookup_parent(store, scope, text, at).map(|(_, found)| found) != Some(obj) {
            continue;
        }
        if let Some((_, names)) = matches.iter_mut().find(|(have, _)| *have == typ) {
            names.push(name.into_owned());
            continue;
        }
        for (have, names) in &mut matches {
            if equivalent(store, typ, *have) {
                names.push(name.to_string());
            }
        }
    }
    matches
}

/// gopls's `equivalentTypes`: whether a name of the type `want` fits
/// where the type `got` is wanted.
fn equivalent(store: &Store, want: TypeId, got: TypeId) -> bool {
    if identical(store, want, got) {
        return true;
    }
    if let Type::Basic(rhs) = store.types.get(want)
        && rhs.info().any(Info::UNTYPED)
        && let Some(Type::Basic(lhs)) = under(store, got).map(|under| store.types.get(under))
    {
        let kinds = |info: Info| info.bits() & Info::CONST_TYPE.bits();
        return kinds(rhs.info()) == kinds(lhs.info());
    }
    if store.types.get(want) == Type::Basic(Basic::Invalid) {
        // Go's checker lets an invalid value implement any interface.
        let interface = under(store, got).is_some_and(|under| is_interface(store, under));
        return interface && !gotypes::is_type_param(store, got);
    }
    assignable(store, want, got)
}
