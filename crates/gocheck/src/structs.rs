//! Struct types as written: Go's `structType`, `embeddedFieldIdent`,
//! `declareInSet` and `tag` of `struct.go`.

use gosyntax::ast::{BasicLit, ExprId, Field, FieldList, Id, Ident, StarExpr, StructType};
use gosyntax::literal::{quote_bytes, unquote_bytes};
use gotypes::{Ids, Name, ObjId, Object, TypeId};

use crate::built::{Built, Unchecked, kind};
use crate::checker::Checker;
use crate::code::Code;
use crate::delayed::{Delayed, later};
use crate::index::Indexed;
use crate::report::{at_obj, error, span};
use crate::resolve::ident_text;
use crate::scope::redeclared;
use crate::typexpr::var_type;

/// The fields of a struct type while it is read.
struct Fields {
    /// The fields that the struct gets.
    list: Vec<ObjId>,
    /// A tag for each field that was read, once one has a tag: none
    /// is Go's nil. Go adds the tag of a field that is refused too,
    /// so a tag can stand beside a later field.
    tags: Option<Vec<Name>>,
    /// The names of the fields: Go's `objset`.
    names: Ids,
    /// The fields in `names`, in the order they went in.
    named: Vec<ObjId>,
}

/// The struct type that `written` is: Go's `structType`.
pub fn struct_type(check: &mut Checker<'_>, written: StructType) -> TypeId {
    let tree = check.tree();
    let list: FieldList = tree.get(written.fields);
    let mut fields = Fields {
        list: Vec::with_capacity(list.list.len()),
        tags: None,
        names: Ids::with_room(list.list.len()),
        named: Vec::new(),
    };
    for field in tree.list(list.list) {
        let typ = var_type(check, field.ty);
        let tag = tag(check, field.tag);
        let names = tree.list(field.names);
        for &name in names {
            add(check, &mut fields, name, (typ, tag, false));
        }
        if names.is_empty() {
            embed(check, &mut fields, *field, (typ, tag));
        }
    }
    let tags = fields.tags.unwrap_or_default();
    check.store.types.struct_of(&fields.list, &tags)
}

/// Adds the field that the type of `field` names by itself, and
/// checks later that the type can be embedded.
fn embed(check: &mut Checker<'_>, fields: &mut Fields, field: Field, (typ, tag): (TypeId, Name)) {
    let Some(name) = embedded_field_ident(check, field.ty) else {
        // The parser gives an embedded field a name, or the blank
        // name where none is written.
        check.decline(Unchecked::Syntax);
        return;
    };
    add(check, fields, name, (typ, tag, true));
    let file = check.env.file;
    let expr = field.ty;
    later(check, Delayed::Embedded { file, expr, typ });
}

/// Adds the field `ident` of the type `typ` with `tag`, unless
/// another field has its name: the `add` of Go's `structType`.
fn add(
    check: &mut Checker<'_>,
    fields: &mut Fields,
    ident: Id<Ident>,
    (typ, tag, embedded): (TypeId, Name, bool),
) {
    if tag != Name::EMPTY && fields.tags.is_none() {
        fields.tags = Some(vec![Name::EMPTY; fields.list.len()]);
    }
    if let Some(tags) = &mut fields.tags {
        tags.push(tag);
    }
    let name = check.store.names.intern(ident_text(check, ident));
    let pos = check
        .files
        .lift(check.env.file, check.tree().get(ident).pos);
    let object = Object::field(pos, Some(check.pkg), name, embedded).of(Some(typ));
    let obj = check.store.objects.push(object);
    if name != Name::BLANK && !declare_in_set(check, fields, obj) {
        return;
    }
    fields.list.push(obj);
    if let Some(info) = check.found() {
        info.record_def(ident, Some(obj));
    }
}

/// Whether the field `obj` is the first of its name, and the error
/// for one that is not: Go's `declareInSet`.
fn declare_in_set(check: &mut Checker<'_>, fields: &mut Fields, obj: ObjId) -> bool {
    let store = &*check.store;
    let place = fields.names.place(store, store.objects.get(obj));
    let Some(&other) = fields.named.get(place) else {
        fields.named.push(obj);
        return true;
    };
    let at = at_obj(check, obj);
    redeclared(check, at, (obj, other), "");
    false
}

/// The identifier that names an embedded field of the type `e`: Go's
/// `embeddedFieldIdent`. The parser puts a name, a name selected
/// of another (`p.T`), either with type arguments, or a pointer to
/// one of these, where a field is embedded.
fn embedded_field_ident(check: &Checker<'_>, mut e: ExprId) -> Option<Id<Ident>> {
    loop {
        let built = kind(e);
        e = if let Built::Ident(id) = built {
            return Some(id);
        } else if let Built::Selector(id) = built {
            return Some(check.tree().get(id).sel);
        } else if let Built::Star(star) = built {
            // The parser puts no pointer to a pointer there.
            check.tree().get::<StarExpr>(star).x
        } else {
            Indexed::of(check.tree(), e)?.x
        };
    }
}

/// The tag that the literal `lit` is, or no tag with an error for
/// what is no string: Go's `tag`.
///
/// A tag that is no UTF-8 is declined: the names of the store are
/// texts.
fn tag(check: &mut Checker<'_>, lit: Option<Id<BasicLit>>) -> Name {
    let Some(lit) = lit else {
        return Name::EMPTY;
    };
    let node: BasicLit = check.tree().get(lit);
    let text = node.value(check.src());
    let Ok(tag) = unquote_bytes(&text) else {
        let msg = format!("incorrect tag syntax: {}", quote_bytes(&text));
        error(check, span(check, lit), Code::InvalidSyntaxTree, msg);
        return Name::EMPTY;
    };
    let Ok(tag) = std::str::from_utf8(&tag) else {
        check.decline(Unchecked::Syntax);
        return Name::EMPTY;
    };
    check.store.names.intern(tag)
}
