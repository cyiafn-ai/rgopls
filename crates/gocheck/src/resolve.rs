//! The objects of the package scope: Go's `collectObjects` for the
//! declarations that are built, and what it calls.

use std::num::NonZeroU32;

use goconstant::make_unknown;
use gosyntax::ast::{
    Decl as DeclKind, DeclId, ExprId, GenDecl, Id, Ident, ImportSpec, Pos, Spec, TypeSpec,
    ValueSpec,
};
use gosyntax::token::Token;
use gotypes::{Name, ObjId, ObjKind, Object, ScopeId, VarKind, new_scope};

use crate::checker::Checker;
use crate::code::Code;
use crate::declinfo::{Decl, Declares, Group};
use crate::funcs::{associate_methods, declare_func};
use crate::imports::{close_imports, import_spec};
use crate::operand::expr_text;
use crate::report::{error, span};
use crate::scope::declare;

/// The spec that a constant takes its type and its values from: its
/// own, or the last one above it that has any. Go's `last`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Origin {
    /// The type.
    pub typ: Option<ExprId>,
    /// The values, as a spec holds them.
    pub spec: ValueSpec,
    /// Where the spec is, among the positions of all files.
    pub pos: Pos,
}

/// Gives each file its scope, imports what it imports and declares
/// the objects of the package: Go's `collectObjects`.
pub fn collect_objects(check: &mut Checker<'_>) {
    for file in check.members.clone() {
        check.enter(file);
        let root = check.tree().file();
        if let (Some(name), Some(info)) = (root.name, check.info.get_mut(file)) {
            info.record_def(name, None);
        }
        // A file that the parser gave up on has no position, and
        // then its scope has none either.
        let extent = if root.package_pos.is_valid() {
            check.files.extent(file)
        } else {
            [Pos::NONE; 2]
        };
        let scope = new_scope(check.store, Some(check.scope), extent);
        if let Some(info) = check.info.get_mut(file) {
            info.set_scope(scope);
        }
        // Where the imports of the file are looked for: the directory
        // of the file as the place of its name gives it.
        let dir = if check.tree().all::<ImportSpec>().is_empty() {
            String::new()
        } else {
            let name = root.name.map_or(Pos::NONE, |name| span(check, name).pos);
            check.files.dir(name)
        };
        for &decl in check.tree().list(root.decls) {
            walk_decl(check, decl, (scope, &dir));
        }
    }
    close_imports(check);
    associate_methods(check);
}

/// A spec of a declaration as Go's `walkDecl` hands it on.
#[derive(Clone, Copy, Debug)]
pub enum Walked {
    /// Constants, with the spec they take their type and values from
    /// and what `Declares::Const` says of them.
    Const(Id<ValueSpec>, Origin, Declares),
    /// Variables.
    Var(Id<ValueSpec>),
    /// A type.
    Type(Id<TypeSpec>),
    /// An imported package.
    Import(Id<ImportSpec>),
}

/// Hands each spec of the declaration `decl` to `found`, once Go's
/// `arityMatch` has checked its names and values: Go's `walkDecl`.
pub fn walk_specs<F>(check: &mut Checker<'_>, decl: Id<GenDecl>, mut found: F)
where
    F: FnMut(&mut Checker<'_>, Walked),
{
    let decl: GenDecl = check.tree().get(decl);
    let mut last: Option<Origin> = None;
    for (iota, &spec) in check.tree().list(decl.specs).iter().enumerate() {
        let id = match spec.kind() {
            Spec::Value(id) => id,
            Spec::Type(id) => {
                found(check, Walked::Type(id));
                continue;
            }
            Spec::Import(id) => {
                found(check, Walked::Import(id));
                continue;
            }
        };
        let spec: ValueSpec = check.tree().get(id);
        if decl.tok == Token::Var {
            arity_match(check, id, None);
            found(check, Walked::Var(id));
            continue;
        }
        let own = spec.ty.is_some() || !spec.values.is_empty();
        let inherited = !own && last.is_some();
        if own {
            last = Some(Origin {
                typ: spec.ty,
                spec,
                pos: span(check, id).pos,
            });
        }
        let origin = *last.get_or_insert_with(Origin::default);
        arity_match(check, id, Some(&origin));
        let iota = u32::try_from(iota).unwrap_or(u32::MAX);
        found(
            check,
            Walked::Const(id, origin, Declares::Const { inherited, iota }),
        );
    }
}

/// Declares what the declaration `decl` declares: Go's `walkDecl`
/// with the function that `collectObjects` gives it. An import is
/// declared in the scope `file.0` of the file and looked for in the
/// directory `file.1`.
fn walk_decl(check: &mut Checker<'_>, decl: DeclId, file: (ScopeId, &str)) {
    match decl.kind() {
        DeclKind::Gen(decl) => walk_specs(check, decl, |check, walked| match walked {
            Walked::Const(spec, origin, what) => {
                declare_constants(check, &check.tree().get(spec), &origin, what);
            }
            Walked::Var(spec) => declare_vars(check, &check.tree().get(spec)),
            Walked::Type(spec) => declare_type(check, spec),
            Walked::Import(spec) => import_spec(check, spec, file),
        }),
        DeclKind::Func(decl) => declare_func(check, decl),
        DeclKind::Bad(_) => {}
    }
}

/// Declares the constants that `spec` names, with the type and the
/// values of `origin`.
fn declare_constants(check: &mut Checker<'_>, spec: &ValueSpec, origin: &Origin, what: Declares) {
    let tree = check.tree();
    let values = tree.list(origin.spec.values);
    for (at, &ident) in tree.list(spec.names).iter().enumerate() {
        let name = ident_text(check, ident);
        let obj = new_object(check, (ident, name), what);
        let decl = Decl {
            obj,
            file: check.env.file,
            typ: origin.typ,
            init: values.get(at).copied(),
            what,
            on_path: false,
            deps: Vec::new(),
        };
        declare_pkg_obj(check, (ident, name), decl);
    }
}

/// Declares the variables that `spec` names. Several names with one
/// value are a group: Go gives them one `declInfo`.
fn declare_vars(check: &mut Checker<'_>, spec: &ValueSpec) {
    let tree = check.tree();
    let (names, values) = (tree.list(spec.names), tree.list(spec.values));
    let shared = values.len() == 1 && names.len() > 1;
    if shared {
        check.groups.push(Group {
            lhs: Vec::with_capacity(names.len()),
            owner: None,
            emitted: false,
        });
    }
    let group = shared.then(|| u32::try_from(check.groups.len()).ok());
    let what = Declares::Var(group.flatten().and_then(NonZeroU32::new));
    for (at, &ident) in names.iter().enumerate() {
        let name = ident_text(check, ident);
        let obj = new_object(check, (ident, name), what);
        let decl = Decl {
            obj,
            file: check.env.file,
            typ: spec.ty,
            init: values.get(if shared { 0 } else { at }).copied(),
            what,
            on_path: false,
            deps: Vec::new(),
        };
        let declared = declare_pkg_obj(check, (ident, name), decl);
        let group = Checker::group_of(what).and_then(|group| check.groups.get_mut(group));
        if let Some(group) = group {
            group.lhs.push(obj);
            group.owner = group.owner.or(declared);
        }
    }
}

/// Reports names without a value and values without a name: Go's
/// `arityMatch`. The values of a constant are those of `origin`, and
/// a variable has its own and may have none.
fn arity_match(check: &mut Checker<'_>, spec: Id<ValueSpec>, origin: Option<&Origin>) {
    let tree = check.tree();
    let own: ValueSpec = tree.get(spec);
    let names = own.names.len();
    let values = origin.map_or(own.values.len(), |origin| origin.spec.values.len());
    let code = Code::WrongAssignCount;
    if origin.is_none() && values == 0 {
        // The parser gives a variable without a value a type, a bad
        // one if none is written, so nothing is missing for Go.
    } else if names < values {
        if let Some(&extra) = tree.list(own.values).get(names) {
            let msg = format!("extra init expr {}", expr_text(check, Some(extra)));
            error(check, span(check, extra), code, msg);
        } else if let Some(origin) = origin {
            let msg = format!("extra init expr at {}", check.files.position(origin.pos));
            error(check, span(check, spec), code, msg);
        }
    } else if (origin.is_some() || values != 1)
        && let Some(&bare) = tree.list(own.names).get(values)
    {
        let msg = format!("missing init expr for {}", ident_text(check, bare));
        error(check, span(check, bare), code, msg);
    }
}

/// A new object for the identifier `ident`, which is `name`: a
/// constant, a variable or a type name, as `what` says.
pub fn new_object(
    check: &mut Checker<'_>,
    (ident, name): (Id<Ident>, &str),
    what: Declares,
) -> ObjId {
    let name = check.store.names.intern(name);
    let pos = check
        .files
        .lift(check.env.file, check.tree().get(ident).pos);
    let pkg = Some(check.pkg);
    match what {
        Declares::Const { .. } => {
            let object = Object::new(ObjKind::Nil, pos, pkg, name);
            check.store.objects.push_const(object, make_unknown())
        }
        Declares::Var(_) => new_var(check, VarKind::Package, pos, name),
        Declares::Type { .. } => {
            let object = Object::new(ObjKind::TypeName, pos, pkg, name);
            check.store.objects.push(object)
        }
        Declares::Func(_) => check.store.objects.push(Object::func(pos, pkg, name)),
    }
}

/// A new variable of the kind `kind` at `pos`, named `name`, of this
/// package: Go's `newVar`.
pub fn new_var(check: &mut Checker<'_>, kind: VarKind, pos: Pos, name: Name) -> ObjId {
    let object = Object::var(kind, pos, Some(check.pkg), name);
    check.store.objects.push(object)
}

/// The spec `id` of a type, its name, and a declaration with a new
/// object for the type, a definition or an alias.
pub fn type_spec_decl<'a>(check: &mut Checker<'a>, id: Id<TypeSpec>) -> (TypeSpec, &'a str, Decl) {
    let spec: TypeSpec = check.tree().get(id);
    let name = ident_text(check, spec.name);
    let what = Declares::Type {
        spec: id,
        alias: spec.assign.is_valid(),
    };
    let decl = Decl {
        obj: new_object(check, (spec.name, name), what),
        file: check.env.file,
        typ: Some(spec.ty),
        init: None,
        what,
        on_path: false,
        deps: Vec::new(),
    };
    (spec, name, decl)
}

/// Declares the type of the spec `id`, a definition or an alias.
fn declare_type(check: &mut Checker<'_>, id: Id<TypeSpec>) {
    let (spec, name, decl) = type_spec_decl(check, id);
    if let Some(at) = declare_pkg_obj(check, (spec.name, name), decl) {
        check.type_decls.push(u32::try_from(at).unwrap_or(u32::MAX));
    }
}

/// Declares the object of `decl`, which the identifier `ident`
/// names `name`, in the package scope, and answers the number of its
/// declaration: Go's `declarePkgObj` and `declare`. A name that only
/// a function may have gets no declaration.
///
/// An object that is declared twice stays out of the scope and is
/// checked all the same.
fn declare_pkg_obj(
    check: &mut Checker<'_>,
    (ident, name): (Id<Ident>, &str),
    decl: Decl,
) -> Option<usize> {
    let reserved = match name {
        "init" => Some((Code::InvalidInitDecl, "cannot declare init - must be func")),
        "main" if package_is_main(check) => {
            Some((Code::InvalidMainDecl, "cannot declare main - must be func"))
        }
        _ => None,
    };
    if let Some((code, msg)) = reserved {
        error(check, span(check, ident), code, msg.to_owned());
        return None;
    }
    let obj = decl.obj;
    let at = push_decl(check, decl);
    declare(check, check.scope, Some(ident), obj, Pos::NONE);
    Some(at)
}

/// Adds the declaration `decl` and answers its number, which is one
/// less than the order its object gets: Go's `objMap` and `setOrder`.
pub fn push_decl(check: &mut Checker<'_>, decl: Decl) -> usize {
    let at = check.decls.len();
    let order = u32::try_from(at + 1).unwrap_or(u32::MAX);
    if let Some(object) = check.store.objects.get_mut(decl.obj) {
        object.order = order;
    }
    check.decls.push(decl);
    at
}

/// Whether the package is `main`, where only a function can be `main`.
pub fn package_is_main(check: &Checker<'_>) -> bool {
    let package = check.store.packages.get(check.pkg);
    package.is_some_and(|package| check.store.names.get(package.name) == "main")
}

/// The name that the identifier `id` of the file is.
pub fn ident_text<'a>(check: &Checker<'a>, id: Id<Ident>) -> &'a str {
    let ident: Ident = check.tree().get(id);
    std::str::from_utf8(ident.name(check.src())).unwrap_or("_")
}
