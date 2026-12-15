//! The search of one package with the checker's types: gopls's
//! `localImplementations`.
//!
//! It finds the types whose method sets relate to the type of a query,
//! those declared in functions too, unlike the index of `msets`.

use gocheck::FileInfo;
use gosyntax::ast::{Id, Ident, Node, Pos, Spec, Tree};
use gotypes::{Lookup, ObjId, ObjKind, Store, is_alias, is_interface, lookup_field_or_method};
use protocol::Range;

use super::msets::{Ensured, ensure_pointer, is_generic_method, method_id, methods};
use super::unify::unify;
use super::{NO_IDENTIFIER, Relation, type_of_object, type_or_method};
use crate::golang::File;
use crate::golang::find::{innermost, inspect};

/// What is looked for in a package: the type or method declared at
/// a place of one of its files, as that package has it.
#[derive(Clone, Copy, Debug)]
pub struct Query {
    /// The type, or a pointer to it.
    pub typ: Ensured,
    /// The method, for a query about one.
    pub method: Option<ObjId>,
    /// The name that declares it.
    pub ident: Id<Ident>,
    /// Where the store has that name.
    pub pos: Pos,
}

/// Why a package has no query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unasked {
    /// gopls's words.
    Said(&'static str),
    /// The name there declares no type or method: a bug of gopls.
    Odd,
}

/// The query of the type or method declared by the name at `offset`
/// of `file`, whose package the checker found `info` in.
///
/// # Errors
///
/// What gopls says where no name is there, and [`Unasked::Odd`]
/// where it names no type or method.
pub fn query(file: &File, info: &FileInfo, store: &Store, offset: usize) -> Result<Query, Unasked> {
    let tree = file.tree();
    let pos = Pos::at(u32::try_from(offset).unwrap_or(u32::MAX));
    let path = innermost(tree, file.src().len(), pos, pos);
    let Some(Node::Expr(x)) = path.last().copied() else {
        return Err(Unasked::Said(NO_IDENTIFIER));
    };
    let gosyntax::ast::Expr::Ident(ident) = x.kind() else {
        return Err(Unasked::Said(NO_IDENTIFIER));
    };
    let obj = info.def(ident).and_then(gocheck::Declared::object);
    let obj = obj.ok_or(Unasked::Odd)?;
    let (typ, method) = type_or_method(store, obj).ok_or(Unasked::Odd)?;
    let object = store.objects.get(obj).ok_or(Unasked::Odd)?;
    Ok(Query {
        typ: ensure_pointer(store, typ),
        method,
        ident,
        pos: object.pos,
    })
}

/// Whether `x` has every method of the interface `y` with a signature
/// that unifies with that of `y`: gopls's `implements`, which tells
/// whether some instance of a generic type may implement it.
#[must_use]
pub fn implements(store: &Store, x: Ensured, y: Ensured) -> bool {
    if !is_interface(store, y.typ) {
        return false;
    }
    let set = methods(store, y);
    set.selections().iter().all(|selection| {
        let wanted = selection.obj;
        let Some(object) = store.objects.get(wanted) else {
            return false;
        };
        let name = store.names.get(object.name);
        let found = lookup_field_or_method(store, x.typ, x.pointer, (object.pkg, name));
        let Lookup::Found { obj, .. } = found else {
            return false;
        };
        let is_func = store
            .objects
            .get(obj)
            .is_some_and(|found| matches!(found.kind, ObjKind::Func { .. }));
        let signature = |obj| type_of_object(store, obj);
        is_func
            && !is_generic_method(store, obj)
            && signature(obj)
                .zip(object.typ)
                .is_some_and(|(x, y)| unify(store, x, y))
    })
}

/// Whether `candidate` relates to the query type `query` in a way of
/// `want`.
#[must_use]
pub fn related(store: &Store, query: Ensured, candidate: Ensured, want: Relation) -> bool {
    (want.has(Relation::SUPERTYPE) && implements(store, query, candidate))
        || (want.has(Relation::SUBTYPE) && implements(store, candidate, query))
}

/// Whether the type `error` relates to the query type in a way of
/// `want`, for which gopls names the `error` of the file of the
/// built-ins.
#[must_use]
pub fn relates_to_error(store: &Store, query: Ensured, want: Relation) -> bool {
    let error = Ensured {
        typ: store.universe.error,
        pointer: false,
    };
    related(store, query, error, want)
}

/// What the search of a file finds.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Hits {
    /// The names of types declared in the file.
    pub types: Vec<Range>,
    /// Methods of such types, which may be declared elsewhere.
    pub methods: Vec<ObjId>,
}

/// The types declared in `file`, but aliases and the query's own, whose
/// non-empty method sets relate to the query in a way of `want`, or
/// for a query about a method their methods of its id.
pub fn search(file: &File, info: &FileInfo, store: &Store, query: &Query, want: Relation) -> Hits {
    let tree = file.tree();
    let mut hits = Hits::default();
    for name in type_names(tree) {
        if name == query.ident {
            continue;
        }
        let def = info.def(name).and_then(gocheck::Declared::object);
        let Some((obj, typ)) = def.and_then(|obj| Some((obj, type_of_object(store, obj)?))) else {
            continue;
        };
        if is_alias(store, obj) {
            continue;
        }
        let candidate = ensure_pointer(store, typ);
        if !related(store, query.typ, candidate, want) {
            continue;
        }
        let set = methods(store, candidate);
        if set.selections().is_empty() {
            continue;
        }
        let Some(method) = query.method else {
            let ident = tree.get(name);
            hits.types.extend(file.range(ident.pos, ident.end()));
            continue;
        };
        let id = method_id(store, method);
        let same = |&obj: &ObjId| {
            let pos = store.objects.get(obj).map(|object| object.pos);
            pos != Some(query.pos) && method_id(store, obj) == id
        };
        let mut objs = set.selections().iter().map(|selection| selection.obj);
        hits.methods.extend(objs.find(same));
    }
    hits
}

/// The names of the type specs of `tree`, in the order of
/// `ast.Inspect`.
fn type_names(tree: &Tree) -> Vec<Id<Ident>> {
    let mut names = Vec::new();
    inspect(tree, Node::File, |node| {
        if let Node::Spec(spec) = node
            && let Spec::Type(spec) = spec.kind()
        {
            names.push(tree.get(spec).name);
        }
        true
    });
    names
}
