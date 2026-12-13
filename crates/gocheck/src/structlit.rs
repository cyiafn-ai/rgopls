//! The elements of a struct literal: the struct case of Go's
//! `compositeLit`, with `fieldPath` of `lookup.go` and the `trie` of
//! `trie.go`.

use std::collections::BTreeMap;
use std::ops::Bound;

use gosyntax::ast::{CompositeLit, ExprId, Id, Ident, KeyValueExpr};
use gosyntax::token::is_exported;
use gotypes::{Lookup, ObjId, ObjKind, Object, Path, Struct, TypeId, deref};

use crate::ask::{common_under, lookup_field_or_method};
use crate::assign::assignment;
use crate::built::{Built, kind};
use crate::builtins::under_of_plain;
use crate::checker::Checker;
use crate::code::Code;
use crate::expr::generic_expr;
use crate::operand::{Operand, expr_text, type_text};
use crate::report::{error, span, span_of, within};
use crate::resolve::ident_text;
use crate::selector::{Alt, alternative};
use crate::version::Since;

/// What is said of a literal that has elements with and without
/// keys.
const MIXTURE: &str = "mixture of field:value and value elements in struct literal";

/// The context of the assignment of an element to its field.
const CONTEXT: &str = "struct literal";

/// A struct type under the type that a literal is written with.
#[derive(Clone, Copy)]
struct Target {
    /// The struct type.
    under: TypeId,
    /// The type whose elements are written.
    base: TypeId,
}

/// Checks the elements of the struct literal `written`, which is `e`,
/// against the fields `fields` of the type `base`. The first element
/// says whether all have keys. `x` is an operand to work with.
pub fn struct_lit(
    check: &mut Checker<'_>,
    x: &mut Operand,
    (written, e): (CompositeLit, ExprId),
    (fields, base): (Struct, TypeId),
) {
    let elts = check.tree().list(written.elts);
    let (Some(&first), Some(under)) = (elts.first(), common_under(check.store, base)) else {
        return;
    };
    let target = Target { under, base };
    if let Built::KeyValue(_) = kind(first) {
        let mut visited = Visited::new(fields.fields.len());
        for &elt in elts {
            keyed(check, x, elt, (target, &mut visited));
        }
        return;
    }
    for (at, &elt) in elts.iter().enumerate() {
        if let Built::KeyValue(_) = kind(elt) {
            error(
                check,
                span(check, elt),
                Code::MixedStructLit,
                MIXTURE.to_owned(),
            );
            continue;
        }
        generic_expr(check, x, elt);
        let Some(field) = field(check, fields, at) else {
            let typ = type_text(check, base);
            let msg = format!("too many values in struct literal of type {typ}");
            error(check, span_of(check, x), Code::InvalidStructLit, msg);
            break;
        };
        if hidden(check, field) {
            let name = check.store.names.get(field.name);
            let typ = type_text(check, base);
            let msg = format!(
                "implicit assignment to unexported field {name} in struct literal of type {typ}"
            );
            error(check, span_of(check, x), Code::UnexportedLitField, msg);
            continue;
        }
        assignment(check, x, field.typ, CONTEXT);
    }
    if elts.len() < fields.fields.len() {
        let typ = type_text(check, base);
        let all = fields.fields.of(&check.store.types.pools().objs);
        let all = all
            .iter()
            .filter_map(|&field| check.store.objects.get(field));
        let hint = if all.into_iter().any(|field| hidden(check, field)) {
            " (type has unexported fields - use key:value pairs)"
        } else {
            ""
        };
        let msg = format!("too few values in struct literal of type {typ}{hint}");
        let at = within(check, e, written.rbrace);
        error(check, at, Code::InvalidStructLit, msg);
    }
}

/// Whether the field `field` is one of another package that does not
/// export it, so that no literal by position can give it a value.
fn hidden(check: &Checker<'_>, field: &Object) -> bool {
    !is_exported(check.store.names.get(field.name)) && field.pkg != Some(check.pkg)
}

/// The field `at` of the struct `fields`, or none if it has fewer
/// fields.
fn field<'c>(check: &'c Checker<'_>, fields: Struct, at: usize) -> Option<&'c Object> {
    let store = &*check.store;
    let &field = fields.fields.of(&store.types.pools().objs).get(at)?;
    store.objects.get(field)
}

/// Checks the element `elt` of a struct literal whose elements have
/// keys: the value first, so that nothing of it is lost to an error
/// in the key, then the key, which must name a field, and the value
/// against the field.
fn keyed(
    check: &mut Checker<'_>,
    x: &mut Operand,
    elt: ExprId,
    (target, visited): (Target, &mut Visited),
) {
    let Built::KeyValue(pair) = kind(elt) else {
        error(
            check,
            span(check, elt),
            Code::MixedStructLit,
            MIXTURE.to_owned(),
        );
        return;
    };
    let pair: KeyValueExpr = check.tree().get(pair);
    generic_expr(check, x, pair.value);
    let Built::Ident(key) = kind(pair.key) else {
        let key = expr_text(check, Some(pair.key));
        let msg = format!("invalid field name {key} in struct literal");
        error(check, span(check, elt), Code::InvalidLitField, msg);
        return;
    };
    let Some((field, index)) = key_field(check, key, target) else {
        return;
    };
    if let Some(info) = check.found() {
        info.record_use(key, field);
    }
    let typ = check.store.objects.get(field).and_then(|field| field.typ);
    if let Some(typ) = typ {
        assignment(check, x, Some(typ), CONTEXT);
    }
    let Some((other, shared)) = visited.insert(index.as_slice(), field) else {
        return;
    };
    let (name, taken) = (check.name_of(field), check.name_of(other));
    let msg = if field == other {
        format!("duplicate field name {name} in struct literal")
    } else if shared < index.as_slice().len() {
        format!("cannot specify promoted field {name} and enclosing embedded field {taken}")
    } else {
        format!("cannot specify embedded field {name} and enclosed promoted field {taken}")
    };
    error(check, span(check, elt), Code::DuplicateLitField, msg);
}

/// The field that the key `key` of a struct literal names and the way
/// to it, or none after Go's error: for a name that is no field, for
/// a field of an embedded struct before go1.27, and for a field
/// behind an embedded pointer.
fn key_field(check: &mut Checker<'_>, key: Id<Ident>, target: Target) -> Option<(ObjId, Path)> {
    let name = ident_text(check, key);
    let wanted = (Some(check.pkg), name);
    let found = lookup_field_or_method(check, target.under, false, wanted);
    let Lookup::Found {
        obj,
        index,
        indirect,
    } = found
    else {
        let typ = type_text(check, target.base);
        let missing = format!("unknown field {name} in struct literal of type {typ}");
        let alt = alternative(check, target.under, false, name);
        let alt = alt.map(|(alt, how)| (check.store.names.get(alt.name), how));
        let msg = match alt {
            None => missing,
            Some((alt, Alt::Misspelled)) => format!("{missing}, but does have {alt}"),
            Some((alt, Alt::Unexported)) => format!("{missing}, but does have unexported {alt}"),
            Some((alt, Alt::Inaccessible)) => {
                format!("cannot refer to unexported field {alt} in struct literal of type {typ}")
            }
        };
        error(check, span(check, key), Code::MissingLitField, msg);
        return None;
    };
    let field = check.store.objects.get(obj);
    let (code, msg) = if !field.is_some_and(|field| matches!(field.kind, ObjKind::Var { .. })) {
        (Code::MissingLitField, format!("{name} is not a field"))
    } else if index.as_slice().len() > 1 && !check.env.lang.allows(Since::Go1_27) {
        let path = field_path(check, target.under, index.as_slice());
        let typ = type_text(check, target.base);
        let what = format!("use of promoted field {path} in struct literal of type {typ}");
        check.version_error(span(check, key), Since::Go1_27, &what);
        return None;
    } else if indirect {
        let msg = format!("invalid implicit pointer indirection to reach {name}");
        (Code::InvalidLitField, msg)
    } else {
        return Some((obj, index));
    };
    error(check, span(check, key), code, msg);
    None
}

/// The names of the fields on the way `index` from the struct type
/// `typ`, joined with dots: Go's `fieldPath`.
fn field_path(check: &mut Checker<'_>, mut typ: TypeId, index: &[u32]) -> String {
    let mut names = Vec::with_capacity(index.len());
    for &at in index {
        let (pointee, _) = deref(check.store, typ);
        let under = under_of_plain(check, pointee);
        let store = &*check.store;
        let Some(gotypes::Type::Struct(fields)) = under else {
            break;
        };
        let fields = fields.fields.of(&store.types.pools().objs);
        let field = usize::try_from(at).ok().and_then(|at| fields.get(at));
        let Some(field) = field.and_then(|&field| store.objects.get(field)) else {
            break;
        };
        names.push(field.name);
        typ = field.typ.unwrap_or(typ);
    }
    let names: Vec<&str> = names
        .iter()
        .map(|&name| check.store.names.get(name))
        .collect();
    names.join(".")
}

/// The fields that the keys of a struct literal have named so far, by
/// the way to each: Go's `trie`. Two ways meet if one is the start of
/// the other, as the way to an embedded struct is of the way to a
/// field of it.
struct Visited {
    /// The fields of the struct itself, each at its number.
    top: Vec<Option<ObjId>>,
    /// The fields of embedded structs, by the way to each.
    deep: BTreeMap<Vec<u32>, ObjId>,
}

impl Visited {
    /// No field of a struct of `count` fields.
    fn new(count: usize) -> Self {
        Self {
            top: vec![None; count],
            deep: BTreeMap::new(),
        }
    }

    /// Notes the field `field` at the way `key`: Go's `insert`. If a
    /// way that is noted meets it, nothing is noted, and the answer
    /// is the field of that way and how many steps the two share.
    /// Of several ways that go on behind `key`, Go picks the one with
    /// the lowest numbers, which is the first in the order of the
    /// map.
    fn insert(&mut self, key: &[u32], field: ObjId) -> Option<(ObjId, usize)> {
        let first = key.first().and_then(|&at| usize::try_from(at).ok());
        let slot = first.and_then(|at| self.top.get_mut(at))?;
        if let Some(taken) = *slot {
            return Some((taken, 1));
        }
        let before = (2..=key.len()).find_map(|len| {
            let taken = self.deep.get(key.get(..len)?)?;
            Some((*taken, len))
        });
        if before.is_some() {
            return before;
        }
        let mut behind = self
            .deep
            .range::<[u32], _>((Bound::Included(key), Bound::Unbounded));
        if let Some((way, &taken)) = behind.next()
            && way.starts_with(key)
        {
            return Some((taken, key.len()));
        }
        if key.len() == 1 {
            *slot = Some(field);
        } else {
            self.deep.insert(key.to_vec(), field);
        }
        None
    }
}
