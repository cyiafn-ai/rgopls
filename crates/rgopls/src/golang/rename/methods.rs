//! The checks of a renamed method: gopls's `checkMethod`, which keeps
//! every type that must satisfy an interface satisfying it, by
//! renaming the methods coupled to the one renamed or by refusing.

use gosyntax::ast::{Pos, TypeSpec};
use gosyntax::literal::quote;
use gotypes::{
    Lookup, ObjId, Object, Qualifier, Selection, Type, TypeId, is_interface,
    lookup_field_or_method, method_set, type_string, unalias,
};

use super::super::objects::kind;
use super::Unbuilt;
use super::check::Renamer;
use super::satisfy::{Constraint, constraints};

/// gopls's `checkMethod` for the method `from`.
pub(super) fn method<'a>(r: &mut Renamer<'a>, from: ObjId, object: &'a Object) {
    let Some(recv) = receiver(r, object) else {
        r.unbuilt = Some(Unbuilt::Odd);
        return;
    };
    let done = if is_interface(r.package.store, recv) {
        abstract_method(r, from, object, recv)
    } else {
        concrete_method(r, from, object, recv)
    };
    if !done {
        r.selections(from, object);
    }
}

/// Whether `obj` is a method of an interface.
pub(super) fn is_abstract(r: &Renamer<'_>, obj: ObjId) -> bool {
    let recv = r.object(obj).and_then(|object| receiver(r, object));
    recv.is_some_and(|recv| is_interface(r.package.store, recv))
}

/// The type of the receiver of the method `object`.
pub(super) fn receiver(r: &Renamer<'_>, object: &Object) -> Option<TypeId> {
    let store = r.package.store;
    let Type::Signature(at) = store.types.get(object.typ?) else {
        return None;
    };
    r.object(store.types.signature(at).recv?)?.typ
}

/// The text of `typ` as Go's `%s` writes it, with package paths.
fn type_text(r: &Renamer<'_>, typ: TypeId) -> String {
    type_string(r.package.store, Some(typ), Qualifier::Path)
}

/// The method `name` of `typ` as the package of `object` sees it,
/// if a lookup finds one.
fn look_up(
    r: &Renamer<'_>,
    typ: TypeId,
    addressable: bool,
    object: &Object,
    name: &str,
) -> Option<(ObjId, usize)> {
    let store = r.package.store;
    match lookup_field_or_method(store, typ, addressable, (object.pkg, name)) {
        Lookup::Found { obj, index, .. } => Some((obj, index.as_slice().len())),
        Lookup::Ambiguous(_) | Lookup::NeedsPointer | Lookup::Missing => None,
    }
}

/// The method `name` in the method set of `typ`, as the package of
/// `object` sees it.
fn selected(r: &Renamer<'_>, typ: TypeId, object: &Object, name: &str) -> Option<Selection> {
    let store = r.package.store;
    method_set(store, typ)
        .lookup(store, object.pkg, name)
        .cloned()
}

/// The constraints of the package: gopls's `satisfy`, which a
/// package with errors has none of, with a conflict each time it
/// is asked.
fn satisfy(r: &mut Renamer<'_>) -> Vec<Constraint> {
    if let Some(flaw) = r.package.flaw {
        let store = r.package.store;
        let path = store
            .packages
            .get(r.package.pkg)
            .map_or("", |pkg| store.names.get(pkg.path));
        let (from, to) = (quote(&r.from), quote(r.to));
        r.errorf(
            Pos::NONE,
            format!(
                "renaming {from} to {to} not possible because {} in {} has errors",
                quote(flaw),
                quote(path)
            ),
        );
        return Vec::new();
    }
    let package = r.package;
    r.satisfied
        .get_or_insert_with(|| constraints(&package))
        .clone()
}

/// The first line of a conflict of a renamed method.
fn renaming_method(r: &mut Renamer<'_>, object: &Object, what: &str) {
    let (name, to) = (quote(r.name(object)), quote(r.to));
    r.errorf(object.pos, format!("renaming this {what}{name} to {to}"));
}

/// The checks of a method of an interface, and the methods that
/// it takes along. Whether a conflict ended them.
fn abstract_method<'a>(r: &mut Renamer<'a>, from: ObjId, object: &'a Object, recv: TypeId) -> bool {
    let name = r.name(object);
    if let Some((prev, _)) = look_up(r, recv, false, object, r.to) {
        renaming_method(r, object, "interface method ");
        about_method(r, prev, "\twould conflict with this method");
        return true;
    }
    embedding_interfaces(r, object, name);
    for key in satisfy(r) {
        let Some(lsel) = selected(r, key.lhs, object, name) else {
            continue;
        };
        let Some(rsel) = selected(r, key.rhs, object, name) else {
            continue;
        };
        let coupled = if lsel.obj == from {
            rsel.obj
        } else if rsel.obj == from {
            lsel.obj
        } else {
            continue;
        };
        if !is_interface(r.package.store, key.rhs) && ambiguous(r, object, key, (&rsel, coupled)) {
            return true;
        }
        if !r.change_methods {
            r.unbuilt = Some(Unbuilt::Odd);
            return true;
        }
        r.check(coupled);
    }
    false
}

/// gopls's check of the named interfaces that have the method
/// and one of the new name, which goes on after a conflict.
fn embedding_interfaces(r: &mut Renamer<'_>, object: &Object, name: &str) {
    let mut found = Vec::new();
    for unit in r.package.units {
        let tree = unit.file.tree();
        let specs = tree.ids::<TypeSpec>();
        found.extend(specs.filter_map(|spec| {
            let named = unit.info.def(tree.get(spec).name)?.object()?;
            interface_clash(r, named, object, name).map(|clash| (named, clash))
        }));
    }
    for (named, clash) in found {
        renaming_method(r, object, "interface method ");
        about_method(r, clash, "\twould conflict with this method");
        if let Some(named) = r.object(named) {
            let text = format!("\tin named interface type {}", quote(r.name(named)));
            r.errorf(named.pos, text);
        }
    }
}

/// The method `r.to` of the interface that the type name `named`
/// declares, if it has the method `name` too.
fn interface_clash(r: &Renamer<'_>, named: ObjId, object: &Object, name: &str) -> Option<ObjId> {
    let typ = r.object(named)?.typ?;
    if !is_interface(r.package.store, typ) {
        return None;
    }
    look_up(r, typ, false, object, name)?;
    look_up(r, typ, false, object, r.to).map(|(clash, _)| clash)
}

/// A line about the object `obj`, at its place.
fn about_method(r: &mut Renamer<'_>, obj: ObjId, text: &str) {
    if let Some(object) = r.object(obj) {
        r.errorf(object.pos, text.to_owned());
    }
}

/// gopls's check that the type of `key` that is no interface still
/// selects the same method through the interface once its method
/// `rsel`, coupled to `coupled`, has the new name. Whether it
/// does not, with the conflict noted.
fn ambiguous(
    r: &mut Renamer<'_>,
    object: &Object,
    key: Constraint,
    (rsel, coupled): (&Selection, ObjId),
) -> bool {
    let Some(rto) = selected(r, key.rhs, object, r.to) else {
        return false;
    };
    let depth =
        |selection: &Selection| isize::try_from(selection.index.as_slice().len()).unwrap_or(0);
    let delta = depth(rsel) - depth(&rto);
    if delta < 0 {
        return false;
    }
    renaming_method(r, object, "method ");
    let (to, rhs, lhs) = (r.to, type_text(r, key.rhs), type_text(r, key.lhs));
    let rto_recv = method_receiver(r, rto.obj);
    if delta == 0 {
        r.errorf(
            Pos::NONE,
            format!("\twould make the {to} method of {rhs} invoked via interface {lhs} ambiguous"),
        );
        about_method(r, rto.obj, &format!("\twith ({rto_recv}).{to}"));
    } else {
        r.errorf(
            Pos::NONE,
            format!("\twould change the {to} method of {rhs} invoked via interface {lhs}"),
        );
        let coupled_recv = method_receiver(r, coupled);
        about_method(r, coupled, &format!("\tfrom ({coupled_recv}).{to}"));
        about_method(r, rto.obj, &format!("\tto ({rto_recv}).{to}"));
    }
    true
}

/// The text of the receiver type of the method `obj`.
fn method_receiver(r: &Renamer<'_>, obj: ObjId) -> String {
    let recv = r.object(obj).and_then(|method| receiver(r, method));
    recv.map_or_else(String::new, |recv| type_text(r, recv))
}

/// The checks of a method of a type that is no interface, and the
/// methods of interfaces that it takes along. Whether a conflict
/// ended them.
fn concrete_method<'a>(r: &mut Renamer<'a>, from: ObjId, object: &'a Object, recv: TypeId) -> bool {
    let store = r.package.store;
    let name = r.name(object);
    if let Some((prev, 1)) = look_up(r, recv, true, object, r.to) {
        renaming_method(r, object, "method ");
        if let Some(prev) = r.object(prev) {
            let text = format!("\twould conflict with this {}", kind(store, prev));
            r.errorf(prev.pos, text);
        }
        return true;
    }
    for key in satisfy(r) {
        if is_interface(store, key.rhs) {
            continue;
        }
        let rsel = selected(r, key.rhs, object, name);
        if rsel.is_none_or(|rsel| rsel.obj != from) {
            continue;
        }
        let Some(imeth) = selected(r, key.lhs, object, name).map(|lsel| lsel.obj) else {
            continue;
        };
        if !r.change_methods {
            unassignable(r, object, key.rhs, imeth);
            return true;
        }
        r.check(imeth);
    }
    false
}

/// gopls's conflict of a renamed method that the type `rhs` needs
/// to satisfy the interface of the method `imeth`.
fn unassignable(r: &mut Renamer<'_>, object: &Object, rhs: TypeId, imeth: ObjId) {
    let store = r.package.store;
    renaming_method(r, object, "method ");
    let Some(iface) = r.object(imeth).and_then(|imeth| receiver(r, imeth)) else {
        return;
    };
    let named = match store.types.get(unalias(store, iface)) {
        Type::Named(at) => store
            .types
            .named_at(at)
            .and_then(|named| r.object(named.obj)),
        Type::Basic(_)
        | Type::Array(_)
        | Type::Slice(_)
        | Type::Pointer(_)
        | Type::Map { .. }
        | Type::Chan { .. }
        | Type::Tuple(_)
        | Type::Struct(_)
        | Type::Union(_)
        | Type::TypeParam(_)
        | Type::Signature(_)
        | Type::Interface(_)
        | Type::Alias(_) => None,
    };
    let (pos, text) = named.map_or_else(
        || (object.pos, type_text(r, iface)),
        |named| (named.pos, format!("interface {}", r.name(named))),
    );
    let rhs = type_text(r, rhs);
    r.errorf(
        pos,
        format!("\twould make {rhs} no longer assignable to {text}"),
    );
    let (iface, name) = (type_text(r, iface), r.name(object));
    about_method(
        r,
        imeth,
        &format!("\t(rename {iface}.{name} if you intend to change both types)"),
    );
}
