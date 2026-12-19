//! The names in scope at the place and the candidates made where no
//! name fits: gopls's `lexical`, `injectType` and the literal and
//! unimported notes beside them.

use std::collections::HashSet;

use gocheck::Declared;
use gosyntax::ast::{Expr, ExprId, Id, Ident, Node, Pos, Spec, Stmt};
use gotypes::{Basic, ObjId, Type, TypeId, specific_terms, type_string, unalias, under};

use super::candidate::{Candidate, Made, MadeKind, Obj, StandIn};
use super::candidate::{is_pkg_name, is_var, make, pkg_of, pos_of, type_of_obj};
use super::collect::{IMPORT, LITERAL, pow};
use super::deep::STD_SCORE;
use super::deep::has_no_type_params;
use super::keywords::keywords;
use super::matching::{matches_variadic, matching_candidate, matching_type_name};
use super::place::in_const_decl;
use super::typenames::Site;
use super::types::{is_empty_interface, type_is_valid};
use super::{Completer, Switches};
use crate::golang::objects::unpointer;

/// The names in scope at the place, then the keywords: gopls's
/// `lexical`.
pub(super) fn lexical(c: &mut Completer<'_>) {
    let store = c.store;
    let universal = |name| {
        let name = store.names.find(name)?;
        store.scopes.lookup(store.universe.scope, name)
    };
    let (iota, nil) = (universal("iota"), universal("nil"));
    let mut seen: HashSet<&str> = HashSet::new();
    let declared = declared_lhs(c);
    let at = c.stored(c.pos);
    let scopes = c.scopes.clone();
    for (i, scope) in scopes.iter().enumerate() {
        let Some(scope) = *scope else {
            continue;
        };
        let mut objects: Vec<ObjId> = store.scopes.objects(scope).collect();
        objects.sort_by(|&a, &b| gotypes::name(store, a).cmp(gotypes::name(store, b)));
        for obj in objects {
            let Some(object) = store.objects.get(obj) else {
                continue;
            };
            let Some((found_in, obj)) = gotypes::lookup_parent(store, scope, object.name, at)
            else {
                continue;
            };
            if found_in != scope {
                continue;
            }
            let cand = resolve_invalid(c, i, obj);
            let pos = pos_of(c, cand);
            if declared.contains(&pos) {
                continue;
            }
            if Some(obj) == iota && !in_const_decl(c) {
                continue;
            }
            let mut rank = STD_SCORE * pow(0.99, i);
            if Some(obj) == nil {
                rank /= 2.0;
            }
            if seen.insert(gotypes::name(store, obj)) {
                let addressable = is_var(c, cand);
                c.deep.enqueue(Candidate::new(cand, rank, addressable));
            }
        }
    }
    unimported_named(c, &seen);
    if c.opts.has(Switches::UNIMPORTED) {
        super::unimported::packages(c, &seen);
    }
    inject_expected(c);
    keywords(c);
}

/// Adds the expected type as a candidate where no name is one, or the
/// terms of its constraint for a type argument.
fn inject_expected(c: &mut Completer<'_>) {
    let store = c.store;
    let Some(typ) = c.inference.obj_type else {
        return;
    };
    if c.inference.type_name.site != Site::TypeArgument {
        inject_type(c, typ);
    } else if let Type::Interface(_) = store.types.get(typ) {
        for term in specific_terms(store, typ).unwrap_or_default() {
            inject_type(c, term.typ);
        }
    }
}

/// The candidate for the name `obj` of the `i`th scope: the object,
/// or where its type is invalid a variable of a made-up named type
/// that the type it was declared with names: gopls's `resolveInvalid`.
fn resolve_invalid(c: &mut Completer<'_>, i: usize, obj: ObjId) -> Obj {
    let cand = Obj::Real(obj);
    if is_pkg_name(c, cand) || type_is_valid(c.store, type_of_obj(c, cand)) {
        return cand;
    }
    let Some(node) = scope_node(c, i) else {
        return cand;
    };
    let mut name = declared_type(c, node, obj)
        .and_then(|typ| gofmt::print_expr(gofmt::Config::DEFAULT, c.file.source(), typ).ok())
        .map_or_else(String::new, |text| {
            String::from_utf8_lossy(&text).into_owned()
        });
    let pkg = pkg_of(c, cand);
    if let Some(pkg) = pkg {
        let prefix = c.spelling().prefix(c.store, pkg);
        if !prefix.is_empty() {
            name.insert(0, '.');
            name.insert_str(0, &prefix);
        }
    }
    let made = Made {
        name: gotypes::name(c.store, obj).to_owned(),
        typ: Some(Basic::Invalid.id()),
        kind: MadeKind::Var,
        pkg,
        pos: pos_of(c, cand),
        stands_for: Some(StandIn {
            origin: obj,
            type_text: name,
        }),
        imported: None,
    };
    make(c, made)
}

/// Notes that gopls offers the package of the expected named type
/// where the file does not import it.
fn unimported_named(c: &mut Completer<'_>, seen: &HashSet<&str>) {
    let store = c.store;
    let Some(expected) = c.inference.obj_type else {
        return;
    };
    let Type::Named(at) = store.types.get(unalias(store, unpointer(store, expected))) else {
        return;
    };
    let Some(named) = store.types.named(at) else {
        return;
    };
    let Some(pkg) = store.objects.get(named.obj).and_then(|o| o.pkg) else {
        return;
    };
    let Some(package) = store.packages.get(pkg) else {
        return;
    };
    if seen.contains(store.names.get(package.name)) || pkg == c.pkg {
        return;
    }
    let path = store.names.get(package.path);
    let tree = c.tree();
    let imported = tree.all::<gosyntax::ast::ImportSpec>().iter().any(|spec| {
        let lit = tree.get(spec.path);
        c.src()
            .get(lit.pos.offset()..lit.end.offset())
            .and_then(|text| gosyntax::literal::unquote_bytes(text).ok())
            .is_some_and(|unquoted| *unquoted == *path.as_bytes())
    });
    if !imported {
        c.refuse(IMPORT);
    }
}

/// Adds the type `typ` as a candidate where no name is one: gopls's
/// `injectType`.
fn inject_type(c: &mut Completer<'_>, typ: TypeId) {
    let store = c.store;
    let typ = unpointer(store, typ);
    if matches!(store.types.get(typ), Type::Named(_) | Type::Alias(_)) && has_no_type_params(c, typ)
    {
        return;
    }
    literal(c, typ);
    if matches!(store.types.get(typ), Type::Basic(_)) {
        return;
    }
    let name = type_string(store, Some(typ), c.spelling());
    let obj = make(
        c,
        Made {
            name,
            typ: Some(typ),
            kind: MadeKind::TypeName,
            pkg: None,
            pos: Pos::NONE,
            stands_for: None,
            imported: None,
        },
    );
    let mut cand = Candidate::new(obj, STD_SCORE, false);
    if matching_type_name(c, &mut cand) {
        c.deep.enqueue(cand);
    }
}

/// Notes that gopls offers a literal of the type `typ` where it
/// would: gopls's `literal` up to the candidate it makes.
pub(super) fn literal(c: &mut Completer<'_>, typ: TypeId) {
    let store = c.store;
    if !c.opts.has(Switches::SNIPPETS) || matches_variadic(c, typ) {
        return;
    }
    let expected = c.inference.obj_type;
    if expected.is_some_and(|exp| is_empty_interface(store, exp)) {
        return;
    }
    let named = |t: TypeId| matches!(store.types.get(unalias(store, t)), Type::Named(_));
    if named(typ) && expected.is_some_and(|exp| !named(unpointer(store, exp))) {
        return;
    }
    let addressable = under(store, typ).is_some_and(|u| {
        matches!(
            store.types.get(u),
            Type::Struct(_) | Type::Array(_) | Type::Slice(_) | Type::Map(_)
        )
    });
    let obj = make(
        c,
        Made {
            name: String::new(),
            typ: Some(typ),
            kind: MadeKind::Var,
            pkg: None,
            pos: Pos::NONE,
            stands_for: None,
            imported: None,
        },
    );
    let mut cand = Candidate::new(obj, 0.0, addressable);
    if matching_candidate(c, &mut cand)
        && (cand.convert_to.is_none() || c.inference.needs_exact_type)
    {
        c.refuse(LITERAL);
    }
}

/// The node of the path at `i` that holds the `i`th scope, the file
/// for the package scope, and nothing for the universe.
fn scope_node(c: &Completer<'_>, i: usize) -> Option<Node> {
    let node = match i.cmp(&c.path.len()) {
        std::cmp::Ordering::Less => c.path.get(i),
        std::cmp::Ordering::Equal => c.path.last(),
        std::cmp::Ordering::Greater => None,
    };
    node.copied()
}

/// The type written for `obj` by the last value spec or field in
/// `node` that declares it, if one does and writes a type: gopls's
/// `resolveInvalid`.
fn declared_type(c: &Completer<'_>, node: Node, obj: ObjId) -> Option<ExprId> {
    let tree = c.tree();
    let declares = |names: &[Id<Ident>]| {
        names
            .iter()
            .any(|&name| c.info.def(name).and_then(Declared::object) == Some(obj))
    };
    let mut found = None;
    super::super::find::inspect(tree, node, |node| {
        if let Node::Spec(spec) = node {
            let Spec::Value(spec) = spec.kind() else {
                return true;
            };
            let spec = tree.get(spec);
            if declares(tree.list(spec.names)) {
                found = spec.ty;
            }
            return false;
        }
        if let Node::Field(field) = node {
            let field = tree.get(field);
            if declares(tree.list(field.names)) {
                found = Some(field.ty);
            }
            return false;
        }
        true
    });
    found
}

/// The places of the names on the left of the declaration or
/// assignment around the place, in the store: gopls's
/// `enclosingDeclLHS`.
fn declared_lhs(c: &Completer<'_>) -> Vec<Pos> {
    let tree = c.tree();
    for &node in &c.path {
        if let Node::Spec(spec) = node
            && let Spec::Value(spec) = spec.kind()
        {
            let names = tree.list(tree.get(spec).names);
            return names.iter().map(|&id| c.stored(tree.get(id).pos)).collect();
        }
        if let Node::Stmt(stmt) = node
            && let Stmt::Assign(assign) = stmt.kind()
        {
            let lhs = tree.list(tree.get(assign).lhs);
            return lhs
                .iter()
                .filter_map(|&x| ident_of(x))
                .map(|id| c.stored(tree.get(id).pos))
                .collect();
        }
    }
    Vec::new()
}

/// The name `x` is, if it is a name.
const fn ident_of(x: ExprId) -> Option<Id<Ident>> {
    if let Expr::Ident(id) = x.kind() {
        Some(id)
    } else {
        None
    }
}
