//! Interface types as written: Go's `interfaceType` of `interface.go`.

use gosyntax::ast::{FieldList, Id, Ident, InterfaceType};
use gotypes::{Interface, Name, ObjId, Object, Type, TypeId, VarKind, fill_interface};

use crate::built::Unchecked;
use crate::checker::Checker;
use crate::code::Code;
use crate::delayed::{Delayed, later};
use crate::report::{error, span};
use crate::resolve::ident_text;
use crate::typesets::Written;
use crate::typexpr::type_expr;
use crate::union::parse_union;

/// The interface type that `written` is: Go's `interfaceType`. Its
/// methods get the defined type of the type name `def` for a receiver
/// if the interface is what a type definition defines it as, and the
/// interface itself otherwise.
///
/// The type of the name is read anew for each method, as Go does: a
/// cycle that is no valid one, found while a method before was
/// checked, has made it the invalid type.
///
/// The type set is computed with the checks that wait, or before, when
/// something asks for it: what is wrong with it is reported then
/// (`typesets.rs`).
pub fn interface_type(
    check: &mut Checker<'_>,
    written: Id<InterfaceType>,
    def: Option<ObjId>,
) -> TypeId {
    let tree = check.tree();
    let list: FieldList = tree.get(tree.get(written).methods);
    let elements = tree.list(list.list);
    if elements.is_empty() {
        return check.store.universe.empty_interface;
    }
    let file = check.env.file;
    let interface = check.store.types.push_interface(Interface::EMPTY);
    if let Type::Interface(at) = check.store.types.get(interface) {
        let interface = at;
        check.faces.push(Written {
            interface,
            file,
            node: written,
        });
    }
    let mut methods = Vec::new();
    let mut embeddeds = Vec::new();
    for element in elements {
        let Some(&name) = tree.list(element.names).first() else {
            embeddeds.push(parse_union(check, element.ty));
            continue;
        };
        if ident_text(check, name) == "_" {
            let msg = "methods must have a unique non-blank name".to_owned();
            error(check, span(check, name), Code::BlankIfaceMethod, msg);
            continue;
        }
        let typ = type_expr(check, element.ty);
        let defined = def.and_then(|obj| check.store.objects.get(obj)?.typ);
        let defined = defined.filter(|&typ| matches!(check.store.types.get(typ), Type::Named(_)));
        methods.extend(method(check, name, typ, defined.unwrap_or(interface)));
    }
    fill_interface(check.store, interface, &mut methods, &embeddeds);
    if !methods.is_empty() || !embeddeds.is_empty() {
        later(check, Delayed::TypeSet { file, interface });
    }
    interface
}

/// The method that `name` declares with the function type `typ` and a
/// receiver of the type `recv`.
///
/// The parser gives a method a function type. A tree that is otherwise
/// is declined.
fn method(check: &mut Checker<'_>, name: Id<Ident>, typ: TypeId, recv: TypeId) -> Option<ObjId> {
    let Type::Signature(at) = check.store.types.get(typ) else {
        check.decline(Unchecked::Syntax);
        return None;
    };
    let pos = check.files.lift(check.env.file, check.tree().get(name).pos);
    let pkg = Some(check.pkg);
    let var = Object::var(VarKind::Recv, pos, pkg, Name::EMPTY).of(Some(recv));
    let var = check.store.objects.push(var);
    if let Some(signature) = check.store.types.signature_mut(at) {
        signature.recv = Some(var);
    }
    let text = check.store.names.intern(ident_text(check, name));
    let method = Object::func(pos, pkg, text).of(Some(typ));
    let method = check.store.objects.push(method);
    if let Some(info) = check.found() {
        info.record_def(name, Some(method));
    }
    Some(method)
}
