//! The objects of the package scope: Go's `collectObjects` for the
//! declarations that are built, and what it calls.

use goconstant::make_unknown;
use gosyntax::ast::{Decl as DeclKind, DeclId, ExprId, GenDecl, Id, Ident, Pos, Spec, ValueSpec};
use gotypes::{ObjId, ObjKind, Object, insert, new_scope};

use crate::checker::{Checker, Decl};
use crate::code::Code;
use crate::operand::expr_text;
use crate::report::{at_obj, error, report, span};

/// The spec that a constant takes its type and its values from: its
/// own, or the last one above it that has any. Go's `last`.
#[derive(Clone, Copy, Debug, Default)]
struct Origin {
    /// The type.
    typ: Option<ExprId>,
    /// The values, as a spec holds them.
    spec: ValueSpec,
    /// Where the spec is, among the positions of all files.
    pos: Pos,
}

/// Gives each file its scope and declares the objects of the
/// package: Go's `collectObjects`.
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
        for &decl in check.tree().list(root.decls) {
            walk_decl(check, decl);
        }
    }
}

/// Declares what the declaration `decl` declares: Go's `walkDecl`
/// with the function that `collectObjects` gives it. Every general
/// declaration of a package that is checked declares constants.
fn walk_decl(check: &mut Checker<'_>, decl: DeclId) {
    let DeclKind::Gen(decl) = decl.kind() else {
        return;
    };
    let decl: GenDecl = check.tree().get(decl);
    let mut last: Option<Origin> = None;
    for (iota, &spec) in check.tree().list(decl.specs).iter().enumerate() {
        let Spec::Value(id) = spec.kind() else {
            continue;
        };
        let spec: ValueSpec = check.tree().get(id);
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
        arity_match(check, id, &origin);
        let iota = u32::try_from(iota).unwrap_or(u32::MAX);
        declare_constants(check, &spec, &origin, (iota, inherited));
    }
}

/// Declares the constants that `spec` names, with the type and the
/// values of `origin`.
fn declare_constants(
    check: &mut Checker<'_>,
    spec: &ValueSpec,
    origin: &Origin,
    (iota, inherited): (u32, bool),
) {
    let tree = check.tree();
    let values = tree.list(origin.spec.values);
    for (at, &name) in tree.list(spec.names).iter().enumerate() {
        let decl = Decl {
            obj: ObjId::FIRST,
            file: check.env.file,
            typ: origin.typ,
            init: values.get(at).copied(),
            inherited,
            iota,
            on_path: false,
            deps: Vec::new(),
        };
        declare_pkg_obj(check, name, decl);
    }
}

/// Reports names without a value and values without a name: Go's
/// `arityMatch` for a constant, whose values are those of `origin`.
fn arity_match(check: &mut Checker<'_>, spec: Id<ValueSpec>, origin: &Origin) {
    let tree = check.tree();
    let own: ValueSpec = tree.get(spec);
    let (names, values) = (own.names.len(), origin.spec.values.len());
    let code = Code::WrongAssignCount;
    if names < values {
        if let Some(&extra) = tree.list(own.values).get(names) {
            let msg = format!("extra init expr {}", expr_text(check, Some(extra)));
            error(check, span(check, extra), code, msg);
        } else {
            let msg = format!("extra init expr at {}", check.files.position(origin.pos));
            error(check, span(check, spec), code, msg);
        }
    } else if let Some(&bare) = tree.list(own.names).get(values) {
        let msg = format!("missing init expr for {}", ident_text(check, bare));
        error(check, span(check, bare), code, msg);
    }
}

/// Declares the constant that `ident` names in the package scope:
/// Go's `declarePkgObj` and `declare`.
///
/// An object that is declared twice stays out of the scope and is
/// checked all the same.
fn declare_pkg_obj(check: &mut Checker<'_>, ident: Id<Ident>, decl: Decl) {
    let name = ident_text(check, ident);
    let reserved = match name {
        "init" => Some((Code::InvalidInitDecl, "cannot declare init - must be func")),
        "main" if package_is_main(check) => {
            Some((Code::InvalidMainDecl, "cannot declare main - must be func"))
        }
        _ => None,
    };
    if let Some((code, msg)) = reserved {
        error(check, span(check, ident), code, msg.to_owned());
        return;
    }
    let blank = name == "_";
    let name = check.store.names.intern(name);
    let pos = check.files.lift(decl.file, check.tree().get(ident).pos);
    let object = Object::new(ObjKind::Nil, pos, Some(check.pkg), name);
    let obj = check.store.objects.push_const(object, make_unknown());
    let order = u32::try_from(check.decls.len() + 1).unwrap_or(u32::MAX);
    if let Some(object) = check.store.objects.get_mut(obj) {
        object.order = order;
    }
    check.decls.push(Decl { obj, ..decl });
    if !blank && let Some(other) = insert(check.store, check.scope, obj) {
        let name = check.name_of(obj);
        let parts = [
            (
                at_obj(check, obj),
                format!("{name} redeclared in this block"),
            ),
            (at_obj(check, other), format!("other declaration of {name}")),
        ];
        report(check, Code::DuplicateDecl, false, &parts);
        return;
    }
    if let Some(info) = check.found() {
        info.record_def(ident, Some(obj));
    }
}

/// Whether the package is `main`, where no constant can be `main`.
fn package_is_main(check: &Checker<'_>) -> bool {
    let package = check.store.packages.get(check.pkg);
    package.is_some_and(|package| check.store.names.get(package.name) == "main")
}

/// The name that the identifier `id` of the file is.
pub fn ident_text<'a>(check: &Checker<'a>, id: Id<Ident>) -> &'a str {
    let ident: Ident = check.tree().get(id);
    std::str::from_utf8(ident.name(check.src())).unwrap_or("_")
}
