//! Functions and methods of the package scope: the part of Go's
//! `collectObjects` that declares them, `resolveBaseTypeName`,
//! `funcDecl`, `collectMethods`, `checkFieldUniqueness` and
//! `validRecv`.

use std::collections::HashMap;

use gosyntax::ast::{FieldList, FuncDecl, FuncType, Id, Ident, Pos, unparen};
use gotypes::{
    Basic, Lookup, Name, ObjId, ObjKind, Signature, Store, Type, TypeId, add_method, deref,
    is_valid, same_id, settled, unalias,
};

use crate::ask::{identical, lookup_impl, under};
use crate::built::{Built, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::{decl_of, obj_decl, set_type, type_of};
use crate::declinfo::{Decl, Declares};
use crate::delayed::{Delayed, later};
use crate::operand::type_text;
use crate::recv::Unpacked;
use crate::report::{Span, at_obj, error, report, soft_error, span};
use crate::resolve::{ident_text, new_object, package_is_main, push_decl};
use crate::scope::declare;
use crate::signature::signature;
use crate::tparams::own_type_params;

/// A method whose receiver names its base type, waiting until every
/// type of the package is declared: Go's `methodInfo`.
#[derive(Clone, Copy, Debug)]
pub struct Pending {
    /// The method.
    obj: ObjId,
    /// Whether the receiver is a pointer.
    ptr: bool,
    /// The file of the receiver.
    file: usize,
    /// The name of the base type, as written.
    recv: Id<Ident>,
}

/// How many variables the list `list` declares: one for each name,
/// and one for a field without a name. Go's `FieldList.NumFields`.
fn num_fields(check: &Checker<'_>, list: Option<Id<FieldList>>) -> usize {
    let tree = check.tree();
    let Some(list) = list else {
        return 0;
    };
    let fields = tree.list(tree.get::<FieldList>(list).list);
    fields.iter().map(|field| field.names.len().max(1)).sum()
}

/// Declares the function or method `id`: the `funcDecl` case of Go's
/// `collectObjects`.
///
/// A method is declared in no scope. Neither is `init`, of which a
/// package may have several.
pub fn declare_func(check: &mut Checker<'_>, id: Id<FuncDecl>) {
    let written: FuncDecl = check.tree().get(id);
    let name = ident_text(check, written.name);
    let what = Declares::Func(id);
    let obj = new_object(check, (written.name, name), what);
    if num_fields(check, written.recv) == 0 {
        if let Some(recv) = written.recv {
            let msg = "method has no receiver".to_owned();
            error(check, span(check, recv), Code::BadRecv, msg);
        }
        let code = match name {
            "init" => Some(Code::InvalidInitDecl),
            "main" if package_is_main(check) => Some(Code::InvalidMainDecl),
            _ => None,
        };
        let ty: FuncType = check.tree().get(written.ty);
        own_type_params(check, ty.type_params, code.map(|code| (code, name)));
        if let Some(code) = code
            && (num_fields(check, Some(ty.params)) != 0 || ty.results.is_some())
        {
            let msg = format!("func {name} must have no arguments and no return values");
            soft_error(check, span(check, written.name), code, msg);
        }
        if name == "init" {
            let scope = check.scope;
            if let Some(object) = check.store.objects.get_mut(obj) {
                object.parent = Some(scope);
            }
            record_def(check, written.name, obj);
            if written.body.is_none() {
                let msg = "func init must have a body".to_owned();
                soft_error(check, at_obj(check, obj), Code::MissingInitBody, msg);
            }
        } else {
            declare(check, check.scope, Some(written.name), obj, Pos::NONE);
        }
    } else {
        let tree = check.tree();
        let field = written.recv.and_then(|list| {
            let fields = tree.list(tree.get::<FieldList>(list).list);
            fields.first().copied()
        });
        if let Some(field) = field
            && name != "_"
        {
            check.any_method = true;
            let Unpacked { base, ptr, .. } = Unpacked::of(tree, field.ty);
            if let Built::Ident(recv) = kind(base) {
                let file = check.env.file;
                check.pending.push(Pending {
                    obj,
                    ptr,
                    file,
                    recv,
                });
            }
        }
        record_def(check, written.name, obj);
    }
    push_decl(check, func_decl_info(check, obj, what));
}

/// The declaration of the function `obj`.
const fn func_decl_info(check: &Checker<'_>, obj: ObjId, what: Declares) -> Decl {
    Decl {
        obj,
        file: check.env.file,
        typ: None,
        init: None,
        what,
        on_path: false,
        deps: Vec::new(),
    }
}

/// Notes that the identifier `ident` declares `obj`.
fn record_def(check: &mut Checker<'_>, ident: Id<Ident>, obj: ObjId) {
    if let Some(info) = check.found() {
        info.record_def(ident, Some(obj));
    }
}

/// Joins each method to the defined type that its receiver names, if
/// there is one: the end of Go's `collectObjects`.
pub fn associate_methods(check: &mut Checker<'_>) {
    for pending in std::mem::take(&mut check.pending) {
        let Some((ptr, base)) = resolve_base_type_name(check, pending) else {
            continue;
        };
        if let Some(object) = check.store.objects.get_mut(pending.obj)
            && let ObjKind::Func { has_ptr_recv, .. } = &mut object.kind
        {
            *has_ptr_recv = ptr;
        }
        check.methods.entry(base).or_default().push(pending.obj);
    }
}

/// The defined type that the receiver of `pending` names, through
/// aliases, and whether a pointer leads to it: Go's
/// `resolveBaseTypeName`. The aliases are read as written, in the files
/// that declare them, since none is checked yet.
fn resolve_base_type_name(check: &Checker<'_>, pending: Pending) -> Option<(bool, ObjId)> {
    let (mut ptr, mut file, mut name) = (pending.ptr, pending.file, pending.recv);
    let mut seen = Vec::new();
    loop {
        let tree = &check.files.get(file)?.parsed.tree;
        let src = check.files.get(file)?.src;
        let text = std::str::from_utf8(tree.get(name).name(src)).ok()?;
        let found = check
            .store
            .scopes
            .lookup(check.scope, check.store.names.find(text)?)?;
        let object = check.store.objects.get(found)?;
        if object.kind != ObjKind::TypeName || seen.contains(&found) {
            return None;
        }
        let decl = check.decls.get(decl_of(check, found)?)?;
        let Declares::Type { spec, alias } = decl.what else {
            return None;
        };
        if !alias {
            return Some((ptr, found));
        }
        seen.push(found);
        file = decl.file;
        let tree = &check.files.get(file)?.parsed.tree;
        // No method is collected for a generic alias.
        if tree.get(spec).type_params.is_some() {
            return None;
        }
        let mut typ = unparen(tree, decl.typ?);
        if let Built::Star(star) = kind(typ) {
            if ptr {
                return None;
            }
            ptr = true;
            typ = unparen(tree, tree.get(star).x);
        }
        let Built::Ident(next) = kind(typ) else {
            return None;
        };
        name = next;
    }
}

/// Checks the function or method `obj`, which `id` declares: Go's
/// `funcDecl`.
///
/// The function has an empty signature while its own is read, so
/// that a use of it then finds a function. The signature is then
/// written into that one.
pub fn func_decl(check: &mut Checker<'_>, obj: ObjId, id: Id<FuncDecl>) {
    let placeholder = check.store.types.push_signature(Signature::EMPTY);
    set_type(check, obj, placeholder);
    let tree = check.tree();
    let written: FuncDecl = tree.get(id);
    let lift = |pos| check.files.lift(check.env.file, pos);
    let extent = [lift(tree.pos(id)), lift(tree.end(id))];
    let read = signature(check, written.ty, extent, written.recv, Some(placeholder));
    if let Type::Signature(at) = check.store.types.get(placeholder)
        && let Some(signature) = check.store.types.signature_mut(at)
    {
        *signature = read;
    }
    if written.body.is_none() && tree.get::<FuncType>(written.ty).type_params.is_some() {
        let msg = "generic function is missing function body".to_owned();
        soft_error(check, span(check, written.name), Code::BadDecl, msg);
    }
    if let Some(body) = written.body {
        let action = Delayed::FuncBody {
            file: check.env.file,
            body,
            sig: placeholder,
            decl: decl_of(check, obj),
            iota: None,
        };
        later(check, action);
    }
}

/// Adds to the defined type that `obj` declares the methods that were
/// joined to it, and reports a name that two of them have: Go's
/// `collectMethods`. A cycle may have made the type of `obj` invalid
/// meanwhile, and then the methods are only compared.
pub fn collect_methods(check: &mut Checker<'_>, obj: ObjId) {
    // Most types have no methods: no hash is computed for them.
    if check.methods.is_empty() {
        return;
    }
    let Some(methods) = check.methods.remove(&obj) else {
        return;
    };
    let typ = type_of(check, obj);
    let base = typ.filter(|&typ| matches!(check.store.types.get(typ), Type::Named(_)));
    if let Some(named) = base {
        later(check, Delayed::FieldUniqueness(named));
    }
    let mut seen: HashMap<Name, ObjId> = HashMap::with_capacity(methods.len());
    for method in methods {
        let Some(name) = check.store.objects.get(method).map(|object| object.name) else {
            continue;
        };
        if let Some(&alt) = seen.get(&name) {
            let other = check
                .store
                .objects
                .get(alt)
                .map_or(Pos::NONE, |alt| alt.pos);
            let msg = format!(
                "method {}.{} already declared at {}",
                check.name_of(obj),
                check.name_of(method),
                check.files.position(other)
            );
            error(check, at_obj(check, method), Code::DuplicateMethod, msg);
            continue;
        }
        seen.insert(name, method);
        if let Some(named) = base {
            add_method(check.store, named, method);
        }
    }
}

/// Reports a field of the struct under the defined type `named` that
/// has the name of one of its methods: Go's `checkFieldUniqueness`.
pub fn check_field_uniqueness(check: &mut Checker<'_>, named: TypeId) {
    let Some(Type::Struct(strukt)) = under(check.store, named).map(|u| check.store.types.get(u))
    else {
        return;
    };
    let Type::Named(at) = check.store.types.get(named) else {
        return;
    };
    let Some(methods) = check.store.types.named(at).map(|named| named.methods) else {
        return;
    };
    let pools = &check.store.types.pools().objs;
    let methods = methods.of(pools).to_vec();
    let fields = strukt.fields.of(pools).to_vec();
    for field in fields {
        let name = check.name_of(field);
        if name == "_" {
            continue;
        }
        // A field of another package that is not exported has another
        // name than a method here.
        let same = |&&method: &&ObjId| same_id(check.store, method, field);
        let Some(&method) = methods.iter().find(same) else {
            continue;
        };
        let name = name.to_owned();
        let mut parts = vec![(
            at_obj(check, method),
            format!("field and method with the same name {name}"),
        )];
        if check
            .store
            .objects
            .get(field)
            .is_some_and(|f| f.pos.is_valid())
        {
            parts.push((at_obj(check, field), format!("other declaration of {name}")));
        }
        report(check, Code::DuplicateFieldAndMethod, false, &parts);
    }
}

/// Reports a receiver `recv`, whose base type is written at `base`,
/// that is not a defined type of the package without a pointer or an
/// interface under it: Go's `validRecv`.
pub fn valid_recv(check: &mut Checker<'_>, base: Span, recv: ObjId) {
    let Some(typ) = check.store.objects.get(recv).and_then(|recv| recv.typ) else {
        return;
    };
    let (rtyp, _) = deref(check.store, typ);
    let atyp = unalias(check.store, rtyp);
    if !is_valid(check.store, atyp) {
        return;
    }
    let node = check.store.types.get(atyp);
    let non_local = || {
        format!(
            "cannot define new methods on non-local type {}",
            type_text(check, rtyp)
        )
    };
    let msg = if let Type::Named(at) = node {
        let owner = check.store.types.named(at).map(|named| named.obj);
        let local = owner.and_then(|owner| check.store.objects.get(owner));
        let local = local.is_some_and(|owner| owner.pkg == Some(check.pkg));
        if !local || owner.is_some_and(|owner| made_by_cgo(check, owner)) {
            non_local()
        } else {
            let under = under(check.store, atyp).map(|u| check.store.types.get(u));
            let cause = match under {
                Some(Type::Basic(Basic::UnsafePointer)) => "unsafe.Pointer",
                Some(Type::Pointer(_) | Type::Interface(_)) => "pointer or interface type",
                Some(_) | None => return,
            };
            format!("invalid receiver type {} ({cause})", type_text(check, rtyp))
        }
    } else if matches!(node, Type::Basic(_)) {
        non_local()
    } else {
        format!("invalid receiver type {}", type_text(check, typ))
    };
    error(check, base, Code::InvalidRecv, msg);
}

/// Whether cgo made the type name `obj`: Go's `isCGoTypeObj`.
fn made_by_cgo(check: &Checker<'_>, obj: ObjId) -> bool {
    let Some(object) = check.store.objects.get(obj) else {
        return false;
    };
    if check.store.names.get(object.name).starts_with("_Ctype_") {
        return true;
    }
    let file = check
        .files
        .locate(object.pos)
        .and_then(|(file, _)| check.files.get(file));
    file.is_some_and(|file| {
        let base = file.name.rsplit('/').next().unwrap_or(file.name);
        base.starts_with("_cgo_")
    })
}

/// Who asks whether a type has the methods of an interface.
#[derive(Clone, Copy)]
pub enum Asker {
    /// Go's `implements`, which wants the cause of a missing method
    /// only if `cause`.
    Implements {
        /// Whether the cause is wanted.
        cause: bool,
    },
    /// A type assertion, which always wants the cause.
    Assertion,
}

/// Checks the methods of `v` that Go's `missingMethod` checks while it
/// asks whether `v` has the methods of the interface `iface`, in its
/// order: each method found until one is missing or differs, and the
/// one of the name in other letters if the caller wants the cause,
/// and the one that differs again for the cause. The
/// lookup of `gotypes` cannot check a declaration, so the checker
/// does it before it asks. For `implements`, Go's `implements` has
/// answered before it looks for methods when either type is invalid,
/// the interface allows every type, or a type set is empty.
pub fn declare_wanted(check: &mut Checker<'_>, (v, iface): (TypeId, TypeId), asker: Asker) {
    let (implements, cause) = match asker {
        Asker::Implements { cause } => (true, cause),
        Asker::Assertion => (false, true),
    };
    if !check.any_method {
        return;
    }
    let wanted = settled(check.store, |store| {
        wanted_methods(store, (v, iface), implements)
    });
    let Some(wanted) = wanted else {
        return;
    };
    for method in wanted {
        let Some(object) = check.store.objects.get(method) else {
            return;
        };
        let pkg = object.pkg;
        let name = check.store.names.get(object.name).to_owned();
        let found = lookup_impl(check, v, (pkg, &name), false);
        let obj = match found {
            Lookup::Found { obj, .. } => obj,
            Lookup::Missing if cause => {
                if let Lookup::Found { obj, .. } = lookup_impl(check, v, (pkg, &name), true) {
                    declare_method(check, obj);
                }
                return;
            }
            Lookup::Missing | Lookup::Ambiguous(_) | Lookup::NeedsPointer => return,
        };
        if !declare_method(check, obj) {
            return;
        }
        let (have, want) = (type_of(check, obj), type_of(check, method));
        if !have
            .zip(want)
            .is_some_and(|(have, want)| identical(check.store, have, want))
        {
            // Go checks the declaration again before it writes the
            // method into the cause: a second report of a cycle.
            if cause {
                declare_method(check, obj);
            }
            return;
        }
    }
}

/// Checks the declaration of `obj` if it is a method of the package,
/// and answers whether it is a function at all.
fn declare_method(check: &mut Checker<'_>, obj: ObjId) -> bool {
    let kind = check.store.objects.get(obj).map(|object| object.kind);
    if !matches!(kind, Some(ObjKind::Func { .. })) {
        return false;
    }
    if let Some(decl) = decl_of(check, obj) {
        obj_decl(check, decl);
    }
    true
}

/// The methods of the interface `iface` that `declare_wanted` walks
/// for `v`, or none where Go answers before it looks for methods.
fn wanted_methods(
    store: &Store,
    (v, iface): (TypeId, TypeId),
    implements: bool,
) -> Option<Vec<ObjId>> {
    let under = |typ| gotypes::under(store, typ);
    let (vu, tu) = (under(v)?, under(iface)?);
    if implements {
        if !is_valid(store, vu) || !is_valid(store, tu) {
            return None;
        }
        if let Type::Pointer(base) = store.types.get(vu)
            && !under(base).is_some_and(|base| is_valid(store, base))
        {
            return None;
        }
    }
    if matches!(store.types.get(vu), Type::Interface(_)) {
        return None;
    }
    let set = gotypes::type_set(store, tu)?;
    if implements && (set.is_all() || set.is_empty()) {
        return None;
    }
    Some(set.methods.iter().map(|method| method.obj).collect())
}
