//! A selector expression `x.f` as Go describes it: Go's `Selection`
//! for a field, a method value and a method expression.

use crate::declare::name;
use crate::id::{List, ObjId, PkgId, TypeId};
use crate::lookup::{Lookup, lookup_field_or_method};
use crate::object::ObjKind;
use crate::path::Path;
use crate::store::Store;
use crate::types::{Signature, Type};
use crate::typestring::{Qualifier, write_signature, write_type, write_type_params};

/// What a selector expression selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKind {
    /// `x.f` is a field of a struct.
    FieldVal,
    /// `x.f` is a method.
    MethodVal,
    /// `T.f` is a method of the type `T`, as a function that takes
    /// the receiver first. Only a checker makes such a selection.
    MethodExpr,
}

/// A selector expression `x.f`: Go's `Selection`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Whether a field or a method is selected.
    pub kind: SelectionKind,
    /// The type of `x`.
    pub recv: TypeId,
    /// The field, or the function that the method is.
    pub obj: ObjId,
    /// The way from `x` to `x.f`.
    pub index: Path,
    /// Whether there was a pointer on the way.
    pub indirect: bool,
}

/// The selection of the field or method `name` of `typ` as package
/// `pkg` sees it, as Go's `LookupSelection`.
#[must_use]
pub fn lookup_selection(
    store: &Store,
    typ: TypeId,
    addressable: bool,
    wanted: (Option<PkgId>, &str),
) -> Option<Selection> {
    let found = lookup_field_or_method(store, typ, addressable, wanted);
    let Lookup::Found {
        obj,
        index,
        indirect,
    } = found
    else {
        return None;
    };
    let kind = match store.objects.get(obj)?.kind {
        ObjKind::Func { .. } => SelectionKind::MethodVal,
        ObjKind::Var { .. } => SelectionKind::FieldVal,
        ObjKind::Const(_)
        | ObjKind::PkgName { .. }
        | ObjKind::TypeName
        | ObjKind::Label { .. }
        | ObjKind::Builtin(_)
        | ObjKind::Nil => return None,
    };
    Some(Selection {
        kind,
        recv: typ,
        obj,
        index,
        indirect,
    })
}

/// The text of a selection, as Go's `SelectionString`:
/// `field (T) f int`, `method (T) m(x int) bool` or
/// `method expr (T) m(T, x int) bool`.
///
/// `None` where Go panics: the selection is a method that has no
/// function type or no receiver.
#[must_use]
pub fn selection_string(
    store: &Store,
    selection: &Selection,
    qualifier: Qualifier,
) -> Option<String> {
    let mut out = String::new();
    out.push_str(match selection.kind {
        SelectionKind::FieldVal => "field (",
        SelectionKind::MethodVal => "method (",
        SelectionKind::MethodExpr => "method expr (",
    });
    write_type(store, &mut out, Some(selection.recv), qualifier);
    out.push_str(") ");
    out.push_str(name(store, selection.obj));
    let typ = store.objects.get(selection.obj).and_then(|obj| obj.typ);
    match (selection.kind, typ.map(|typ| store.types.get(typ))) {
        (SelectionKind::FieldVal, _) => {
            out.push(' ');
            write_type(store, &mut out, typ, qualifier);
        }
        (SelectionKind::MethodVal, Some(Type::Signature(signature))) => {
            let signature = store.types.signature(signature);
            signature.recv?;
            write_signature(store, &mut out, signature, qualifier);
        }
        (SelectionKind::MethodExpr, Some(Type::Signature(signature))) => {
            let signature = store.types.signature(signature);
            write_method_expr(store, &mut out, (selection.recv, signature), qualifier)?;
        }
        (SelectionKind::MethodVal | SelectionKind::MethodExpr, _) => return None,
    }
    Some(out)
}

/// Appends the text of the method `signature` as a function whose
/// first parameter is its receiver, with the type `recv` and the
/// name that the method gave it: the type of Go's `Selection` for a
/// method expression.
fn write_method_expr(
    store: &Store,
    out: &mut String,
    (recv, signature): (TypeId, Signature),
    qualifier: Qualifier,
) -> Option<()> {
    let named = name(store, signature.recv?);
    if !signature.tparams.is_empty() {
        write_type_params(store, out, signature.tparams, qualifier);
    }
    out.push('(');
    if !named.is_empty() {
        out.push_str(named);
        out.push(' ');
    }
    write_type(store, out, Some(recv), qualifier);
    let mut rest = String::new();
    let tparams = List::EMPTY;
    write_signature(
        store,
        &mut rest,
        Signature {
            tparams,
            ..signature
        },
        qualifier,
    );
    // The text of a signature without its type parameters starts
    // with its parameters in parentheses.
    let rest = rest.strip_prefix('(')?;
    if !rest.starts_with(')') {
        out.push_str(", ");
    }
    out.push_str(rest);
    Some(())
}
