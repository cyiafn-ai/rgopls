//! The hover of a `case` or `default` of a type switch: gopls's
//! `hoverTypeCase`, the types of the package of the switched interface
//! that reach the clause and no clause before it.

use gocheck::FileInfo;
use gosyntax::ast::{CaseClause, Expr, ExprId, Id, Stmt, StmtId, Tree, TypeSwitchStmt};
use gotypes::{
    Basic, ObjId, ObjKind, Qualifier, Store, Type, TypeId, identical, is_alias, is_interface,
    is_type_param, method_set, path, pointer_implements, type_string, unalias, unmet,
};

use super::{File, Hover, Told, Types, Unbuilt};

/// A type that a clause may match, one of gopls's candidates, but for
/// nil, which is none.
type Candidate = Option<Typed>;

/// A typed candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Typed {
    /// A defined type of the package.
    Value(TypeId),
    /// A pointer to a defined type of the package, which the store
    /// has no type for.
    Pointer(TypeId),
}

impl Typed {
    /// Whether a value of this type can be assigned to the interface
    /// `iface`, as Go's `AssignableTo`.
    fn assignable(self, store: &Store, iface: TypeId) -> bool {
        match self {
            Self::Value(typ) => unmet(store, typ, iface, false).is_none(),
            Self::Pointer(base) => pointer_implements(store, base, iface),
        }
    }

    /// Whether this is the concrete type `typ`, as Go's `Identical`.
    fn is(self, store: &Store, typ: TypeId) -> bool {
        match self {
            Self::Value(own) => identical(store, own, typ),
            Self::Pointer(base) => {
                let node = store.types.get(unalias(store, typ));
                matches!(node, Type::Pointer(elem) if identical(store, base, elem))
            }
        }
    }

    /// The type as gopls writes it: without packages.
    fn text(self, store: &Store) -> String {
        match self {
            Self::Value(typ) => type_string(store, Some(typ), Qualifier::Bare),
            Self::Pointer(base) => format!("*{}", type_string(store, Some(base), Qualifier::Bare)),
        }
    }
}

/// The candidate as gopls writes it: nil without "untyped".
fn written(store: &Store, candidate: Candidate) -> String {
    candidate.map_or_else(|| "nil".to_owned(), |typed| typed.text(store))
}

/// The type of the case `x`, which gopls takes for nil, an interface or
/// a concrete type.
enum Case {
    Nil,
    Interface(TypeId),
    Concrete(TypeId),
}

/// What the case `x` is, or none where gopls would fail: a case that
/// has no type or an invalid one, or a type parameter, which gopls
/// asks of its terms.
fn case(store: &Store, info: &FileInfo, x: ExprId) -> Option<Case> {
    let typ = info.type_of(x)?.typ;
    if typ == Basic::Invalid.id() || is_type_param(store, typ) {
        None
    } else if identical(store, typ, Basic::UntypedNil.id()) {
        Some(Case::Nil)
    } else if is_interface(store, typ) {
        Some(Case::Interface(typ))
    } else {
        Some(Case::Concrete(typ))
    }
}

impl Case {
    /// Whether the case matches `candidate`.
    fn matches(&self, store: &Store, candidate: Candidate) -> bool {
        match (self, candidate) {
            (Self::Nil, candidate) => candidate.is_none(),
            (_, None) => false,
            (&Self::Interface(iface), Some(typed)) => typed.assignable(store, iface),
            (&Self::Concrete(typ), Some(typed)) => typed.is(store, typ),
        }
    }
}

/// The type of the interface that `switch` asks of and the object
/// that names it, if it is a defined type or an alias of a package.
fn switched(
    tree: &Tree,
    info: &FileInfo,
    types: Types<'_>,
    switch: TypeSwitchStmt,
) -> Option<(TypeId, ObjId)> {
    let store = types.store;
    let guard = if let Stmt::Assign(assign) = switch.assign.kind() {
        // The parser gives a guard one expression.
        *tree.list(tree.get(assign).rhs).first()?
    } else if let Stmt::Expr(stmt) = switch.assign.kind() {
        tree.get(stmt).x
    } else {
        return None;
    };
    let Expr::TypeAssert(assert) = guard.kind() else {
        return None;
    };
    let typ = info.type_of(tree.get(assert).x)?.typ;
    if !is_interface(store, typ) {
        return None;
    }
    let obj = if let Type::Named(at) = store.types.get(typ) {
        store.types.named(at)?.obj
    } else if let Type::Alias(at) = store.types.get(typ) {
        store.types.alias(at)?.obj
    } else {
        return None;
    };
    store.objects.get(obj)?.pkg?;
    Some((typ, obj))
}

/// The candidates of gopls: nil and the defined types, or pointers to
/// them, of the package of `obj` that the package `types.pkg` can name
/// and that implement `iface`, in the order of their names.
fn candidates(types: Types<'_>, (iface, obj): (TypeId, ObjId)) -> Vec<Candidate> {
    let store = types.store;
    let mut found: Vec<Candidate> = vec![None];
    let pkg = store.objects.get(obj).and_then(|object| object.pkg);
    let Some(scope) = pkg
        .and_then(|pkg| store.packages.get(pkg))
        .map(|pkg| pkg.scope)
    else {
        return found;
    };
    let mut objects: Vec<ObjId> = store.scopes.objects(scope).collect();
    objects.sort_by_key(|&obj| {
        store
            .objects
            .get(obj)
            .map(|object| store.names.get(object.name))
    });
    for obj in objects {
        let Some(object) = store.objects.get(obj) else {
            continue;
        };
        let Some(typ) = object.typ.filter(|_| object.kind == ObjKind::TypeName) else {
            continue;
        };
        let reachable = object.pkg == Some(types.pkg) || store.names.is_exported(object.name);
        if is_alias(store, obj) || is_interface(store, typ) || !reachable {
            continue;
        }
        if Typed::Value(typ).assignable(store, iface) {
            found.push(Some(Typed::Value(typ)));
        } else if Typed::Pointer(typ).assignable(store, iface) {
            found.push(Some(Typed::Pointer(typ)));
        }
    }
    found
}

/// The candidates that reach a clause, and whether any case of the
/// clause is an interface.
struct Reached {
    taken: Vec<Candidate>,
    interface: bool,
}

/// The candidates that reach `target` of the clauses `clauses`, each
/// taken by the first clause that matches it. None where gopls would
/// fail.
fn handled(
    tree: &Tree,
    info: &FileInfo,
    store: &Store,
    (clauses, target): (&[StmtId], Id<CaseClause>),
    mut left: Vec<Candidate>,
) -> Option<Reached> {
    for &stmt in clauses {
        let Stmt::Case(at) = stmt.kind() else {
            return None;
        };
        let list = tree.list(tree.get(at).list);
        let cases = list
            .iter()
            .map(|&x| case(store, info, x))
            .collect::<Option<Vec<_>>>()?;
        let (taken, rest) = if cases.is_empty() {
            (left, Vec::new())
        } else {
            left.into_iter()
                .partition(|&candidate| cases.iter().any(|case| case.matches(store, candidate)))
        };
        if at == target {
            let interface = cases.iter().any(|case| matches!(case, Case::Interface(_)));
            return Some(Reached { taken, interface });
        }
        left = rest;
    }
    None
}

/// The signature and the documentation of gopls for the `handled`
/// types of the package `path`, which is `sealed` if the interface
/// has an unexported method.
fn texts(store: &Store, handled: &[Candidate], (path, sealed): (&str, bool)) -> (String, String) {
    let (mut signature, mut doc) = if handled.is_empty() && sealed {
        (
            "matches no types".to_owned(),
            "Matches no types.".to_owned(),
        )
    } else if handled.is_empty() {
        (
            format!("matches no types from {path}"),
            format!("Matches no types from package {path}."),
        )
    } else {
        let at_least = if sealed { "" } else { "at least " };
        let count = handled.len();
        (
            format!("matches {at_least}"),
            format!("Matches {at_least}these {count} types from package {path}:\n\n"),
        )
    };
    for (at, candidate) in handled.iter().enumerate() {
        if at == 3 {
            signature.push_str(" + ");
            signature.push_str(&(handled.len() - 3).to_string());
            signature.push_str(" more");
            break;
        }
        if at > 0 {
            signature.push_str(", ");
        }
        signature.push_str(&written(store, *candidate));
    }
    for candidate in handled {
        doc.push_str("\t- ");
        doc.push_str(&written(store, *candidate));
        doc.push('\n');
    }
    (signature, doc)
}

/// The hover of the clause `clause` of the type switch `switch` in
/// `file`.
pub fn told(
    file: &File,
    info: &FileInfo,
    types: Types<'_>,
    (switch, clause): (StmtId, StmtId),
) -> Hover {
    let (tree, store) = (file.tree(), types.store);
    let (Stmt::TypeSwitch(switch), Stmt::Case(target)) = (switch.kind(), clause.kind()) else {
        return Hover::Nothing;
    };
    let switch = tree.get(switch);
    let Some(iface) = switched(tree, info, types, switch) else {
        return Hover::Nothing;
    };
    let left = candidates(types, iface);
    let clauses = tree.list(tree.get(switch.body).list);
    let Some(Reached {
        taken: handled,
        interface,
    }) = handled(tree, info, store, (clauses, target), left)
    else {
        return Hover::Unbuilt(Unbuilt::TypeCase);
    };
    let clause = tree.get(target);
    if !tree.list(clause.list).is_empty() && !handled.is_empty() && !interface {
        return Hover::Nothing;
    }
    let methods = method_set(store, iface.0);
    let sealed = methods.selections().iter().any(|method| {
        let name = store.objects.get(method.obj).map(|object| object.name);
        name.is_some_and(|name| !store.names.is_exported(name))
    });
    let pkg = store.objects.get(iface.1).and_then(|object| object.pkg);
    let path = pkg.map_or("", |pkg| path(store, pkg));
    let Some(range) = file.range(clause.case_pos, clause.colon.plus(1)) else {
        return Hover::Unbuilt(Unbuilt::Unplaced);
    };
    let (signature, documentation) = texts(store, &handled, (path, sealed));
    let told = Told {
        single_line: signature.clone(),
        synopsis: signature.clone(),
        signature,
        documentation,
        ..Told::default()
    };
    Hover::Told(range, Box::new(told))
}
