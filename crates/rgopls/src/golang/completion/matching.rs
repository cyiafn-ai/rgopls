//! Whether a candidate fits what is expected at the place: gopls's
//! `matchingCandidate` and what it asks.

use gotypes::{
    Array, Basic, Info, Len, Signature, Type, TypeId, assertable_to, comparable, identical,
    is_interface, under,
};

use super::Completer;
use super::candidate::{Candidate, Mod};
use super::candidate::{in_universe, is_field, is_func, is_pkg_name, is_type_name, type_of_obj};
use super::infer::Inference;
use super::place::var_types;
use super::typenames::Site;
use super::types::{
    assignable_to, convertible_to, deslice, is_basic_kind, is_empty_interface, is_untyped,
    kinds_of, signature_of,
};

/// How deep `anyCandType` looks for types derived from a candidate's.
const MAX_DEPTH: usize = 3;

/// Whether the candidate fits what is expected: gopls's
/// `matchingCandidate`. It may add to the candidate's changes.
pub(super) fn matching_candidate(c: &mut Completer<'_>, cand: &mut Candidate) -> bool {
    if is_field(c, cand.obj) && wants_fields(c) {
        return true;
    }
    if is_type_name(c, cand.obj) {
        return matching_type_name(c, cand);
    }
    if c.inference.type_name.wanted {
        return false;
    }
    let inf = std::mem::take(&mut c.inference);
    let matched = cand_type_matches(c, &inf, cand);
    let answer = matched || matches_by_results(c, &inf, cand);
    c.inference = inf;
    answer
}

/// The rest of `matchingCandidate`: a function whose results go to
/// the assignees, and the call of any function.
fn matches_by_results(c: &Completer<'_>, inf: &Inference, cand: &mut Candidate) -> bool {
    let Some(typ) = type_of_obj(c, cand.obj) else {
        return false;
    };
    if let Some(sig) = signature_of(c.store, typ)
        && assignees_match(c, inf, cand, sig)
    {
        cand.mods.push(Mod::Invoke);
        return true;
    }
    if is_func(c, cand.obj) {
        cand.mods.push(Mod::Invoke);
    }
    false
}

/// Whether the place wants names of fields of a struct literal.
pub(super) fn wants_fields(c: &Completer<'_>) -> bool {
    c.enclosing_lit.is_some_and(|lit| lit.wants_fields(c.store))
}

/// Whether the candidate's type, or one derived from it, fits:
/// gopls's `candTypeMatches`.
fn cand_type_matches(c: &mut Completer<'_>, inf: &Inference, cand: &mut Candidate) -> bool {
    let mut expected = Vec::with_capacity(2);
    if let Some(obj_type) = inf.obj_type {
        expected.push(obj_type);
        if inf.variadic
            && let Some(slice) = c.made_type(Type::Slice(obj_type))
        {
            expected.push(slice);
        }
    }
    any_cand_type(c, cand, &mut |this, cand, typ, addressable| {
        cand_type_fits(this, inf, cand, (typ, addressable), &expected)
    })
}

/// Whether the type `typ` derived from the candidate fits one of
/// the types `expected`, the second of which is the slice of a
/// variadic parameter.
fn cand_type_fits(
    c: &mut Completer<'_>,
    inf: &Inference,
    cand: &mut Candidate,
    (typ, addressable): (TypeId, bool),
    expected: &[TypeId],
) -> bool {
    let store = c.store;
    let Some(cand_type) = apply_type_modifiers(c, inf, typ, addressable) else {
        return false;
    };
    if let Some(to) = inf.convertible_to
        && convertible_to(store, cand_type, to)
    {
        return true;
    }
    for (at, &exp) in expected.iter().enumerate() {
        if is_empty_interface(store, exp) {
            continue;
        }
        if !type_matches(store, exp, cand_type) {
            if consider_conversion(c, cand_type, exp, cand) {
                cand.convert_to = Some(exp);
                cand.score *= 0.5;
                return true;
            }
            continue;
        }
        if at == 1 {
            cand.mods.push(Mod::TakeDotDotDot);
        }
        if inf.needs_exact_type && !identical(store, cand_type, exp) {
            cand.convert_to = Some(exp);
            cand.score *= 0.95;
        }
        if is_untyped(store, cand_type)
            && !identical(store, cand_type, exp)
            && !in_universe(c, cand.obj)
        {
            let qualified = cand
                .path
                .first()
                .is_some_and(|&first| is_pkg_name(c, first));
            cand.score *= if qualified { 0.5 } else { 0.75 };
        }
        return true;
    }
    if inf.obj_type.is_none_or(|t| is_empty_interface(store, t)) {
        if !inf.modifiers.is_empty() {
            return true;
        }
        if !inf.obj_kind.is_empty() && inf.obj_kind.meets(kinds_of(store, cand_type)) {
            if inf.obj_kind == super::types::Kinds::FUNC {
                cand.mods.push(Mod::Invoke);
            }
            return true;
        }
    }
    false
}

/// Whether a candidate of the type `from` is offered converted to
/// `to`: gopls's `considerTypeConversion`.
fn consider_conversion(c: &Completer<'_>, from: TypeId, to: TypeId, cand: &Candidate) -> bool {
    let store = c.store;
    if cand
        .path
        .first()
        .is_some_and(|&first| is_pkg_name(c, first))
    {
        return false;
    }
    if matches!(store.types.get(from), Type::TypeParam(_)) {
        return false;
    }
    if !convertible_to(store, from, to) {
        return false;
    }
    !(is_basic_kind(store, from, Info::INTEGER) && is_basic_kind(store, to, Info::STRING))
}

/// Whether `fits` holds for the candidate's type or one derived from
/// it within three steps, and the steps then go before the
/// candidate's changes: gopls's `anyCandType`.
fn any_cand_type<F>(c: &mut Completer<'_>, cand: &mut Candidate, fits: &mut F) -> bool
where
    F: FnMut(&mut Completer<'_>, &mut Candidate, TypeId, bool) -> bool,
{
    let Some(typ) = type_of_obj(c, cand.obj) else {
        return false;
    };
    let addressable = cand.addressable;
    search_types(
        c,
        cand,
        fits,
        (typ, addressable),
        &mut Vec::with_capacity(MAX_DEPTH),
    )
}

/// One step of `anyCandType`'s search.
fn search_types<F>(
    c: &mut Completer<'_>,
    cand: &mut Candidate,
    fits: &mut F,
    (typ, addressable): (TypeId, bool),
    mods: &mut Vec<Mod>,
) -> bool
where
    F: FnMut(&mut Completer<'_>, &mut Candidate, TypeId, bool) -> bool,
{
    if fits(c, cand, typ, addressable) {
        if !mods.is_empty() {
            let mut all = mods.clone();
            all.append(&mut cand.mods);
            cand.mods = all;
        }
        return true;
    }
    if mods.len() == MAX_DEPTH {
        return false;
    }
    for (derived, addressable, m) in derivable_types(c, typ, addressable) {
        mods.push(m);
        let found = search_types(c, cand, fits, (derived, addressable), mods);
        mods.pop();
        if found {
            return true;
        }
    }
    false
}

/// The types that can be made of a value of the type `typ`, with
/// whether they are addressable and how: gopls's `derivableTypes`,
/// in its order.
fn derivable_types(
    c: &mut Completer<'_>,
    typ: TypeId,
    addressable: bool,
) -> Vec<(TypeId, bool, Mod)> {
    let store = c.store;
    let mut derived = Vec::new();
    match under(c.store, typ).map(|u| store.types.get(u)) {
        Some(Type::Signature(at)) => {
            let results = var_types(c, store.types.signature(at).results);
            if let [Some(result)] = results[..] {
                derived.push((result, false, Mod::Invoke));
            }
        }
        Some(Type::Array(array)) => {
            derived.push((array.elem, true, Mod::Index));
            if let Some(slice) = c.made_type(Type::Slice(array.elem)) {
                derived.push((slice, false, Mod::TakeSlice));
            }
        }
        Some(Type::Pointer(elem)) => derived.push((elem, false, Mod::Dereference)),
        Some(Type::Slice(elem)) => derived.push((elem, true, Mod::Index)),
        Some(Type::Map(map)) => derived.push((map.elem, false, Mod::Index)),
        Some(Type::Chan(chan)) => derived.push((chan.elem, false, Mod::ChanRead)),
        _ => {}
    }
    if addressable && let Some(pointer) = c.made_type(Type::Pointer(typ)) {
        derived.push((pointer, false, Mod::Reference));
    }
    derived
}

/// The type a candidate of the type `typ` has after the changes the
/// place makes, or none where one cannot be made: gopls's
/// `applyTypeModifiers`.
fn apply_type_modifiers(
    c: &mut Completer<'_>,
    inf: &Inference,
    mut typ: TypeId,
    addressable: bool,
) -> Option<TypeId> {
    for &m in &inf.modifiers {
        typ = match m {
            Mod::Dereference => {
                let Type::Pointer(elem) = c.store.types.get(under(c.store, typ)?) else {
                    return None;
                };
                elem
            }
            Mod::Reference if addressable => c.made_type(Type::Pointer(typ))?,
            Mod::Reference => return None,
            Mod::ChanRead => {
                let Type::Chan(chan) = c.store.types.get(typ) else {
                    return None;
                };
                chan.elem
            }
            Mod::SliceType
            | Mod::ArrayType(_)
            | Mod::Invoke
            | Mod::TakeSlice
            | Mod::TakeDotDotDot
            | Mod::Index => typ,
        };
    }
    Some(typ)
}

/// The type a type name of the type `typ` has after the changes
/// the place makes: gopls's `applyTypeNameModifiers`.
fn apply_type_name_modifiers(
    c: &mut Completer<'_>,
    mods: &[Mod],
    mut typ: TypeId,
) -> Option<TypeId> {
    for &m in mods {
        typ = match m {
            Mod::Reference => c.made_type(Type::Pointer(typ))?,
            Mod::ArrayType(len) => c.made_type(Type::Array(Array {
                elem: typ,
                len: Len::new(len),
            }))?,
            Mod::SliceType => c.made_type(Type::Slice(typ))?,
            Mod::Dereference
            | Mod::ChanRead
            | Mod::Invoke
            | Mod::TakeSlice
            | Mod::TakeDotDotDot
            | Mod::Index => typ,
        };
    }
    Some(typ)
}

/// Whether a value of the type `typ` fits the variadic parameter
/// whole: gopls's `matchesVariadic`.
pub(super) fn matches_variadic(c: &mut Completer<'_>, typ: TypeId) -> bool {
    if !c.inference.variadic {
        return false;
    }
    let Some(obj_type) = c.inference.obj_type else {
        return false;
    };
    c.made_type(Type::Slice(obj_type))
        .is_some_and(|slice| assignable_to(c.store, typ, slice))
}

/// Whether the results of a function of the type `sig` fit the
/// assignees: gopls's `assigneesMatch`.
fn assignees_match(
    c: &Completer<'_>,
    inf: &Inference,
    cand: &mut Candidate,
    sig: Signature,
) -> bool {
    let store = c.store;
    let assignees = &inf.assignees.types;
    if assignees.is_empty() {
        return false;
    }
    let results = var_types(c, sig.results);
    if results.len() == 1 {
        return false;
    }
    if inf.assignees.variadic
        && assignees.len() == 1
        && assignees
            .first()
            .copied()
            .flatten()
            .and_then(|a| deslice(store, a))
            .is_some_and(|elem| is_empty_interface(store, elem))
    {
        return false;
    }
    let could = if inf.assignees.variadic {
        results.len() + 1 >= assignees.len()
    } else {
        results.len() == assignees.len()
    };
    if !could {
        cand.score /= 2.0;
        return false;
    }
    let mut all = false;
    for (i, result) in results.iter().enumerate() {
        let assignee = if inf.assignees.variadic && i + 1 >= assignees.len() {
            let last = assignees.last().copied().flatten();
            last.map(|last| deslice(store, last).unwrap_or(last))
        } else {
            assignees.get(i).copied().flatten()
        };
        let Some(assignee) = assignee.filter(|&a| a != Basic::Invalid.id()) else {
            continue;
        };
        all = result.is_some_and(|result| type_matches(store, assignee, result));
        if !all {
            break;
        }
    }
    all
}

/// Whether a type name fits what is expected: gopls's
/// `matchingTypeName`.
pub(super) fn matching_type_name(c: &mut Completer<'_>, cand: &mut Candidate) -> bool {
    if !c.inference.type_name.wanted {
        return false;
    }
    let Some(typ) = type_of_obj(c, cand.obj) else {
        return false;
    };
    if type_name_fits(c, typ) {
        return true;
    }
    if !is_interface(c.store, typ)
        && let Some(pointer) = c.made_type(Type::Pointer(typ))
        && type_name_fits(c, pointer)
    {
        cand.mods
            .push(if c.inference.type_name.site == Site::CompositeLit {
                Mod::Reference
            } else {
                Mod::Dereference
            });
        return true;
    }
    false
}

/// The test of `matchingTypeName` for the type `typ`.
fn type_name_fits(c: &mut Completer<'_>, typ: TypeId) -> bool {
    let store = c.store;
    let mods = c.inference.type_name.modifiers.clone();
    let Some(cand_type) = apply_type_name_modifiers(c, &mods, typ) else {
        return false;
    };
    let inf = &c.inference;
    let names = &inf.type_name;
    if let Some(from) = names.assertable_from {
        if identical(store, from, cand_type) {
            return false;
        }
        if let Some(face) =
            under(c.store, from).filter(|&u| matches!(store.types.get(u), Type::Interface(_)))
            && !assertable_to(store, face, cand_type)
        {
            return false;
        }
    }
    let exact = names.site == Site::TypeArgument && names.wanted && inf.needs_exact_type;
    if exact && inf.obj_type.is_some_and(|t| identical(store, cand_type, t)) {
        return true;
    }
    if names.comparable && !comparable(store, cand_type) {
        return false;
    }
    if names
        .seen_cases
        .iter()
        .any(|&seen| identical(store, cand_type, seen))
    {
        return false;
    }
    inf.obj_type
        .is_none_or(|t| assignable_to(store, cand_type, t))
}

/// Whether a candidate of the type `cand` fits the type `exp`, where an
/// untyped constant fits any basic type of its kind: gopls's
/// `typeMatches`.
pub fn type_matches(store: &gotypes::Store, exp: TypeId, cand: TypeId) -> bool {
    let basic = |typ| match under(store, typ).map(|u| store.types.get(u)) {
        Some(Type::Basic(basic)) => Some(basic.info()),
        _ => None,
    };
    if let (Some(mut a), Some(mut b)) = (basic(cand), basic(exp)) {
        if !a.any(Info::UNTYPED) || (b.any(Info::INTEGER) && b.any(Info::UNTYPED)) {
            std::mem::swap(&mut a, &mut b);
        }
        if a.any(Info::UNTYPED) {
            let float = a.any(Info::INTEGER) && b.any(Info::FLOAT);
            let same = a.bits() & Info::CONST_TYPE.bits() == b.bits() & Info::CONST_TYPE.bits();
            if float || same {
                return true;
            }
        }
    }
    assignable_to(store, cand, exp)
}
