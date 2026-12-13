//! What the hover of a field adds to that of a variable: the embedded
//! fields a selection goes through, the receiver its link names, its
//! tag, and its size and offset at its declaration.

use gocheck::FileInfo;
use gosyntax::ast::{Expr, Id, Node, SelectorExpr, Spec};
use gotypes::{ObjId, Selection, Spelling, Store, Type, TypeId, type_string};

use super::File;
use super::decl::Declared;

/// The innermost selector around the name `path` ends with, through
/// which the name may be selected.
pub fn selector(path: &[Node]) -> Option<Id<SelectorExpr>> {
    path.iter().rev().find_map(|&node| {
        if let Node::Expr(x) = node
            && let Expr::Selector(id) = x.kind()
        {
            Some(id)
        } else {
            None
        }
    })
}

/// The fields a selection goes through before what it selects:
/// x/tools' `ImplicitFieldSelections`.
pub fn implicit(store: &Store, selection: &Selection) -> Vec<ObjId> {
    let index = selection.index.as_slice();
    let mut typ = selection.recv;
    let mut fields = Vec::new();
    for &at in index
        .get(..index.len().saturating_sub(1))
        .unwrap_or_default()
    {
        let under = |typ| gotypes::under(store, typ).map(|under| store.types.get(under));
        if let Some(Type::Pointer(elem)) = under(typ) {
            typ = elem;
        }
        let Some(Type::Struct(strukt)) = under(typ) else {
            break;
        };
        let objs = strukt.fields.of(&store.types.pools().objs);
        let Some(&field) = usize::try_from(at).ok().and_then(|at| objs.get(at)) else {
            break;
        };
        fields.push(field);
        let Some(next) = store.objects.get(field).and_then(|object| object.typ) else {
            break;
        };
        typ = next;
    }
    fields
}

/// What gopls appends to the signature of a field that the selector
/// around it selects through embedded fields: ` // through T1, T2`.
pub fn through(store: &Store, info: &FileInfo, path: &[Node], spelling: Spelling<'_>) -> String {
    let parent = path.len().checked_sub(2).and_then(|at| path.get(at));
    let Some(&Node::Expr(x)) = parent else {
        return String::new();
    };
    let Expr::Selector(id) = x.kind() else {
        return String::new();
    };
    let Some(selection) = info
        .selection(id)
        .filter(|sel| sel.index.as_slice().len() > 1)
    else {
        return String::new();
    };
    let types: Vec<String> = implicit(store, selection)
        .into_iter()
        .filter_map(|field| store.objects.get(field)?.typ)
        .map(|typ| type_string(store, Some(typ), spelling))
        .collect();
    if types.is_empty() {
        String::new()
    } else {
        format!(" // through {}", types.join(", "))
    }
}

/// The type that the type declaration around the field `obj` names in
/// the scope of its package, if its struct holds `obj` itself: the
/// receiver gopls's link names first.
pub fn declaring_type(store: &Store, obj: ObjId, file: &File, declared: Declared) -> Option<ObjId> {
    let Spec::Type(spec) = declared.spec?.kind() else {
        return None;
    };
    let tree = file.tree();
    let name = tree.get(tree.get(spec).name).name(file.src());
    let object = store.objects.get(obj)?;
    let scope = store.packages.get(object.pkg?)?.scope;
    let name = store.names.find(std::str::from_utf8(name).ok()?)?;
    let found = store.scopes.lookup(scope, name)?;
    let typ = store.objects.get(found).and_then(|object| object.typ)?;
    let Type::Struct(strukt) = store.types.get(gotypes::under(store, typ)?) else {
        return None;
    };
    let fields = strukt.fields.of(&store.types.pools().objs);
    (fields.contains(&obj)
        && store
            .objects
            .get(found)
            .is_some_and(|object| matches!(object.kind, gotypes::ObjKind::TypeName)))
    .then_some(found)
}

/// The tag of the field that declares an object, as written: what
/// gopls appends to its signature after a blank.
pub fn tag(file: &File, declared: Declared) -> Option<String> {
    let tree = file.tree();
    let lit = tree.get(tree.get(declared.field?).tag?);
    Some(String::from_utf8_lossy(&lit.value(file.src())).into_owned())
}

/// The fields of the innermost struct type around the name that
/// `path` ends with, whose offsets gopls computes.
pub fn struct_fields<'s>(store: &'s Store, info: &FileInfo, path: &[Node]) -> &'s [ObjId] {
    let around = path.iter().rev().find_map(|&node| {
        if let Node::Expr(x) = node
            && matches!(x.kind(), Expr::StructType(_))
        {
            Some(x)
        } else {
            None
        }
    });
    let typ: Option<TypeId> = around.and_then(|x| info.type_of(x)).map(|found| found.typ);
    match typ.map(|typ| store.types.get(typ)) {
        Some(Type::Struct(strukt)) => strukt.fields.of(&store.types.pools().objs),
        _ => &[],
    }
}
