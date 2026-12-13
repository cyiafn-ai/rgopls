//! What the computation of a type set tells the checker: the errors
//! that Go's `computeInterfaceTypeSet` reports when it has a
//! `Checker`.
//!
//! Go computes the type set of an interface when something first asks
//! for it, which can be deep inside a question about types, and
//! reports a method that the set has twice and an element that the Go
//! version does not have right there. `gotypes` computes the set the
//! same way and notes what it found (`gotypes::Watch`). `settle`
//! reports that before the checker reports or puts off anything else
//! and before it goes on in another file, so every error stands where
//! Go has it.

use gosyntax::ast::{ExprId, FieldList, Id, InterfaceType, Pos};
use gotypes::{Found, IfaceRef, ObjId, Type};

use crate::ask::{identical, under};
use crate::checker::{Checker, Env};
use crate::code::Code;
use crate::decl::type_of;
use crate::delayed::{Delayed, later};
use crate::operand::type_text;
use crate::report::{Span, error, report};
use crate::version::Since;

/// Where the elements of an interface are written.
#[derive(Clone, Copy, Debug)]
pub enum Elements {
    /// In an interface type of the tree.
    Type(Id<InterfaceType>),
    /// A constraint written without `interface{}`, which is the one
    /// element.
    Bound(ExprId),
}

/// Where an interface type of the package is written: Go keeps the
/// places of the embedded elements in the interface, as `embedPos`.
#[derive(Clone, Copy, Debug)]
pub struct Written {
    /// The interface.
    pub interface: IfaceRef,
    /// The file.
    pub file: usize,
    /// Its elements in the tree of the file.
    pub elements: Elements,
}

/// Where the element `element` of the interface `interface` is
/// written, counted among its embedded elements.
fn element_pos(check: &Checker<'_>, interface: IfaceRef, element: u32) -> Pos {
    let faces = &check.faces;
    // An interface made by putting type arguments into one of the
    // source has the places of that one.
    let interface = check.store.types.written(interface);
    let found = faces.binary_search_by_key(&interface, |face| face.interface);
    let face = found.ok().and_then(|at| faces.get(at));
    let pos = face.and_then(|face| {
        let tree = &check.files.get(face.file)?.parsed.tree;
        let written = match face.elements {
            Elements::Bound(written) => written,
            Elements::Type(node) => {
                let list: FieldList = tree.get(tree.get(node).methods);
                let mut embedded = tree.list(list.list).iter();
                let mut embedded = embedded.by_ref().filter(|field| field.names.is_empty());
                embedded.nth(usize::try_from(element).ok()?)?.ty
            }
        };
        Some(check.files.lift(face.file, tree.pos(written)))
    });
    pos.unwrap_or(Pos::NONE)
}

/// Where the object `obj` is declared.
fn obj_pos(check: &Checker<'_>, obj: ObjId) -> Pos {
    let object = check.store.objects.get(obj);
    object.map_or(Pos::NONE, |object| object.pos)
}

/// Reports the method `method` at `at` as one that the type set has
/// from `other_at`.
fn duplicate(check: &mut Checker<'_>, at: Pos, method: ObjId, other_at: Pos) {
    let name = check.name_of(method);
    let parts = [
        (Span::at(at), format!("duplicate method {name}")),
        (
            Span::at(other_at),
            format!("other declaration of method {name}"),
        ),
    ];
    report(check, Code::DuplicateDecl, false, &parts);
}

/// Reports the method `method` that an element at `at` brought a
/// second time, after `other` from `other_at`: before go1.14 where
/// the element has a place, and always when the two differ in type.
/// Go checks it when all types are complete.
pub fn overlap(check: &mut Checker<'_>, at: Pos, (method, other): (ObjId, ObjId), other_at: Pos) {
    let types = type_of(check, method).zip(type_of(check, other));
    let same = types.is_some_and(|(typ, other)| identical(check.store, typ, other));
    if !same || at.is_valid() && !check.env.lang.allows(Since::Go1_14) {
        duplicate(check, at, method, other_at);
    }
}

/// Reports the element `element` of `interface`, which needs go1.18:
/// it is no interface, or with `constraint` an interface of another
/// package that only a constraint can be.
fn early(check: &mut Checker<'_>, interface: IfaceRef, element: u32, constraint: bool) {
    let store = &*check.store;
    let embeddeds = store.types.interface(interface).embeddeds;
    let embeddeds = embeddeds.of(&store.types.pools().types);
    let typ = usize::try_from(element)
        .ok()
        .and_then(|at| embeddeds.get(at));
    let Some(&typ) = typ else {
        return;
    };
    let union = under(check.store, typ)
        .filter(|&below| matches!(check.store.types.get(below), Type::Union(_)));
    let what = if constraint {
        format!("embedding constraint interface {}", type_text(check, typ))
    } else {
        union.map_or_else(
            || format!("embedding non-interface type {}", type_text(check, typ)),
            |union| format!("embedding interface element {}", type_text(check, union)),
        )
    };
    let at = Span::at(element_pos(check, interface, element));
    check.version_error(at, Since::Go1_18, &what);
}

/// Reports what the type sets that were computed since the last time
/// found, as Go does while it computes them.
///
/// It is called before everything that can be observed, and nearly
/// always there is nothing: only that question is asked in place.
#[inline]
pub fn settle(check: &mut Checker<'_>) {
    if check.store.types.watch().has_found() {
        report_found(check);
    }
}

/// Reports what the type sets found.
fn report_found(check: &mut Checker<'_>) {
    for found in check.store.types.watch().take() {
        match found {
            Found::Twice {
                interface,
                method,
                from,
                other,
                other_from,
            } => {
                let place = |from: Option<u32>, obj| {
                    from.map_or_else(
                        || obj_pos(check, obj),
                        |element| element_pos(check, interface, element),
                    )
                };
                let (at, other_at) = (place(from, method), place(other_from, other));
                if from.is_none() {
                    duplicate(check, at, method, other_at);
                    continue;
                }
                let file = check.env.file;
                let action = Delayed::Overlap {
                    file,
                    at,
                    methods: (method, other),
                    other_at,
                };
                later(check, action);
            }
            Found::Early { interface, element } => early(check, interface, element, false),
            Found::Constraint { interface, element } => early(check, interface, element, true),
            Found::Long { interface, element } => {
                let at = Span::at(element_pos(check, interface, element));
                let msg = "cannot handle more than 100 union terms (implementation limitation)"
                    .to_owned();
                error(check, at, Code::InvalidUnion, msg);
            }
        }
    }
}

/// Tells the types which Go version the file in hand has, for the
/// type sets that are computed from now on: one before go1.18 leaves
/// out the elements that are no interfaces. Nothing is told for the
/// file that they were told of last.
#[inline]
pub fn watch(check: &mut Checker<'_>) {
    if check.told != check.env.file {
        check.told = check.env.file;
        let elements = check.env.lang.allows(Since::Go1_18);
        check.store.types.watch().read(Some((check.pkg, elements)));
    }
}

/// Goes back to `outer`, what the checker was in the middle of before
/// a declaration, which may have been in another file.
pub fn resume<'a>(check: &mut Checker<'a>, outer: Env<'a>) {
    settle(check);
    check.env = outer;
    watch(check);
}
