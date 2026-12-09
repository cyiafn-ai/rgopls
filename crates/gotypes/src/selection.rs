//! A selector expression `x.f` as Go describes it: Go's `Selection`
//! for a field and for a method value.

use crate::declare::name;
use crate::id::{ObjId, PkgId, TypeId};
use crate::lookup::{Lookup, lookup_field_or_method};
use crate::object::ObjKind;
use crate::path::Path;
use crate::store::Store;
use crate::types::Type;
use crate::typestring::{Qualifier, write_signature, write_type};

/// What a selector expression selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKind {
    /// `x.f` is a field of a struct.
    FieldVal,
    /// `x.f` is a method.
    MethodVal,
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
/// `field (T) f int` or `method (T) m(x int) bool`.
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
        (SelectionKind::MethodVal, _) => return None,
    }
    Some(out)
}
