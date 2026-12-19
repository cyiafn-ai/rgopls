//! The hints of calls: gopls's `parameterNames`, `funcTypeParams` and
//! `ignoredError`.

use gosyntax::ast::{CallExpr, Expr, ExprId, ExprStmt, Id, Ident, Pos};
use gosyntax::ast::{CommentGroup, unindex, unparen};
use gotypes::{ObjId, ObjKind, Type, identical};

use super::{Hint, Shows, Walk, Which};
use crate::golang::objects::{package_level, recv_base};

/// The substrings of a comment on the line of a call that say that its
/// error is dropped on purpose.
const IGNORING: [&[u8]; 4] = [
    b"ignore error",
    b"discard error",
    b"can't fail",
    b"cannot fail",
];

/// Functions of a package, by its path, or methods of a type of it, by
/// the path and the type's name, whose error nobody checks.
type Unchecked = (&'static str, &'static str, &'static [&'static str]);

/// The functions whose error nobody checks, by package path, and the
/// methods, by package path and type name.
const UNCHECKED: [Unchecked; 5] = [
    (
        "fmt",
        "",
        &[
            "Print", "Printf", "Println", "Fprint", "Fprintf", "Fprintln",
        ],
    ),
    (
        "bytes",
        "Buffer",
        &["Write", "WriteByte", "WriteRune", "WriteString"],
    ),
    (
        "strings",
        "Builder",
        &["Write", "WriteByte", "WriteRune", "WriteString"],
    ),
    ("io", "", &["WriteString"]),
    (
        "hash/maphash",
        "Hash",
        &["Write", "WriteByte", "WriteString"],
    ),
];

/// gopls's `parameterNames` for `call`.
pub(super) fn parameter_names(walk: &mut Walk<'_>, call: Id<CallExpr>) {
    let call = walk.tree().get(call);
    let Some(typ) = walk.type_of(call.fun) else {
        return;
    };
    let store = walk.typed.store;
    let Some(Type::Signature(sig)) = walk.core(typ).map(|core| store.types.get(core)) else {
        return;
    };
    let sig = store.types.signature(sig);
    let params = match sig.params.map(|params| store.types.get(params)) {
        Some(Type::Tuple(params)) => params.of(&store.types.pools().objs),
        _ => &[],
    };
    for (at, &arg) in walk.tree().list(call.args).iter().enumerate() {
        let Some(start) = walk.position(walk.tree().pos(arg)) else {
            continue;
        };
        let Some(&param) = params.get(at) else {
            break;
        };
        let name = store
            .objects
            .get(param)
            .map_or("", |param| store.names.get(param.name));
        if name.is_empty() {
            continue;
        }
        if let Expr::Ident(id) = arg.kind()
            && walk.tree().get(id).name(walk.file.src()) == name.as_bytes()
        {
            continue;
        }
        let dots = if sig.variadic && at + 1 == params.len() {
            "..."
        } else {
            ""
        };
        let label = format!("{name}{dots}:");
        let hint = Hint::new(start, &label, Shows::Parameter, (false, true));
        walk.add(Which::ParameterNames, hint);
    }
}

/// gopls's `funcTypeParams` for `call`: the type arguments of the
/// call that the source leaves out.
pub(super) fn type_arguments(walk: &mut Walk<'_>, call: Id<CallExpr>) {
    let tree = walk.tree();
    let fun = tree.get(call).fun;
    let Some(Written {
        id,
        after,
        count: written,
    }) = written_arguments(walk, fun)
    else {
        return;
    };
    let Some(instance) = walk.typed.info.instance(id) else {
        return;
    };
    let store = walk.typed.store;
    let targs = instance.targs.of(&store.types.pools().types);
    let rest = targs.get(written..).unwrap_or_default();
    if rest.is_empty() {
        return;
    }
    let args: Vec<String> = rest.iter().map(|&targ| walk.type_text(targ)).collect();
    let Some(start) = walk.position(after) else {
        return;
    };
    let label = if written == 0 {
        format!("[{}]", args.join(", "))
    } else {
        format!(", {}", args.join(", "))
    };
    walk.add(
        Which::FunctionTypeParameters,
        Hint::new(start, &label, Shows::Type, (false, false)),
    );
}

/// The type arguments that a call writes.
struct Written {
    /// The name of the function called.
    id: Id<Ident>,
    /// Where the written type arguments end, or the name where it has
    /// none.
    after: Pos,
    /// How many it writes.
    count: usize,
}

/// The type arguments that a call of `fun` writes.
fn written_arguments(walk: &Walk<'_>, fun: ExprId) -> Option<Written> {
    let tree = walk.tree();
    if let Expr::Index(index) = fun.kind() {
        let index = tree.get(index);
        let (after, count) = (tree.end(index.index), 1);
        return Some(Written {
            id: named(walk, index.x)?,
            after,
            count,
        });
    }
    if let Expr::IndexList(list) = fun.kind() {
        let list = tree.get(list);
        let indices = tree.list(list.indices);
        let after = indices.last().map_or(Pos::NONE, |&last| tree.end(last));
        let count = indices.len();
        return Some(Written {
            id: named(walk, list.x)?,
            after,
            count,
        });
    }
    let id = named(walk, fun)?;
    Some(Written {
        id,
        after: tree.end(id),
        count: 0,
    })
}

/// The name that `x` is, or selects.
fn named(walk: &Walk<'_>, x: ExprId) -> Option<Id<Ident>> {
    if let Expr::Ident(id) = x.kind() {
        Some(id)
    } else if let Expr::Selector(selector) = x.kind() {
        Some(walk.tree().get(selector).sel)
    } else {
        None
    }
}

/// gopls's `ignoredError` for the statement `stmt`: a call whose
/// last result, an error, is dropped.
pub(super) fn ignored_error(walk: &mut Walk<'_>, stmt: Id<ExprStmt>) {
    let tree = walk.tree();
    let x = tree.get(stmt).x;
    let Expr::Call(call) = x.kind() else {
        return;
    };
    let Some(typed) = walk.typed.info.type_of(x) else {
        return;
    };
    let store = walk.typed.store;
    let mut typ = typed.typ;
    if let Type::Tuple(results) = store.types.get(typ)
        && let [.., last] = results.of(&store.types.pools().objs)
        && results.len() > 1
    {
        let Some(last) = store.objects.get(*last).and_then(|last| last.typ) else {
            return;
        };
        typ = last;
    }
    if !identical(store, typ, store.universe.error) {
        return;
    }
    if callee(walk, call).is_some_and(|callee| unchecked(walk, callee)) {
        return;
    }
    let end = tree.end(stmt);
    if comment_ignores(walk, end) {
        return;
    }
    let Some(position) = walk.position(end) else {
        return;
    };
    let hint = Hint::new(position, " // ignore error", Shows::Nothing, (false, false));
    walk.add(Which::IgnoredError, hint);
}

/// Whether the first comment at or after `end` is on its line and
/// says that the error is dropped on purpose.
fn comment_ignores(walk: &Walk<'_>, end: Pos) -> bool {
    let tree = walk.tree();
    let start = |group: &CommentGroup| {
        tree.list(group.list)
            .first()
            .map_or(Pos::NONE, |first| first.slash)
    };
    let groups = tree.all::<CommentGroup>();
    let at = groups.partition_point(|group| start(group) < end);
    let Some(&group) = groups.get(at) else {
        return false;
    };
    if walk.file.line(start(&group)) != walk.file.line(end) {
        return false;
    }
    let text = group.text(tree, walk.file.src());
    IGNORING
        .iter()
        .any(|sub| text.windows(sub.len()).any(|part| part == *sub))
}

/// The object that `call` calls: x/tools' `typeutil.Callee`.
fn callee(walk: &Walk<'_>, call: Id<CallExpr>) -> Option<ObjId> {
    let tree = walk.tree();
    let info = walk.typed.info;
    let mut fun = unparen(tree, tree.get(call).fun);
    let instance = matches!(fun.kind(), Expr::Index(_) | Expr::IndexList(_));
    fun = unindex(tree, fun);
    let obj = if let Expr::Ident(id) = fun.kind() {
        info.use_of(id)
    } else if let Expr::Selector(selector) = fun.kind() {
        info.selection(selector).map_or_else(
            || info.use_of(tree.get(selector).sel),
            |selection| Some(selection.obj),
        )
    } else {
        None
    }?;
    let kind = walk.typed.store.objects.get(obj)?.kind;
    let func = matches!(kind, ObjKind::Func { .. });
    (!matches!(kind, ObjKind::TypeName) && (func || !instance)).then_some(obj)
}

/// Whether `obj` is a function or method whose error gopls lets
/// pass: `typesinternal.IsFunctionNamed` and `IsMethodNamed`.
fn unchecked(walk: &Walk<'_>, obj: ObjId) -> bool {
    let store = walk.typed.store;
    let Some(object) = store.objects.get(obj) else {
        return false;
    };
    if !matches!(object.kind, ObjKind::Func { .. }) {
        return false;
    }
    let name = store.names.get(object.name);
    let Some(Type::Signature(sig)) = object.typ.map(|typ| store.types.get(typ)) else {
        return false;
    };
    let path = |pkg| gotypes::path(store, pkg);
    let listed = |pkg: Option<gotypes::PkgId>, ty: &str| {
        pkg.is_some_and(|pkg| {
            let named =
                |&(at, of, names): &Unchecked| of == ty && path(pkg) == at && names.contains(&name);
            UNCHECKED.iter().any(named)
        })
    };
    if store.types.signature(sig).recv.is_none() {
        return listed(object.pkg.filter(|_| package_level(store, object)), "");
    }
    let type_name = recv_base(store, obj)
        .and_then(|(_, named)| store.types.named_at(named))
        .and_then(|named| store.objects.get(named.obj));
    type_name.is_some_and(|type_name| {
        let pkg = type_name.pkg.filter(|_| package_level(store, type_name));
        listed(pkg, store.names.get(type_name.name))
    })
}
