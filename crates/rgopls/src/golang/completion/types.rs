//! What a completion asks of types: gopls's `objKind`, `candKind`
//! and the small predicates of `util.go`.

use gotypes::{Basic, Info, Store, Type, TypeId, implements, unalias, under};

/// The kinds of type a candidate may be expected to have, as bits:
/// gopls's `objKind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kinds(u32);

impl Kinds {
    /// An array, or a pointer to one.
    pub const ARRAY: Self = Self(1 << 1);
    /// A slice.
    pub const SLICE: Self = Self(1 << 2);
    /// A channel.
    pub const CHAN: Self = Self(1 << 3);
    /// A map.
    pub const MAP: Self = Self(1 << 4);
    /// A string.
    pub const STRING: Self = Self(1 << 6);
    /// An integer.
    pub const INT: Self = Self(1 << 7);
    /// A boolean.
    pub const BOOL: Self = Self(1 << 8);
    /// A slice or array of bytes.
    pub const BYTES: Self = Self(1 << 9);
    /// A pointer.
    pub const PTR: Self = Self(1 << 10);
    /// An interface.
    pub const INTERFACE: Self = Self(1 << 11);
    /// A floating-point number.
    pub const FLOAT: Self = Self(1 << 12);
    /// A complex number.
    pub const COMPLEX: Self = Self(1 << 13);
    /// What implements `error`.
    pub const ERROR: Self = Self(1 << 14);
    /// What has `String() string`.
    pub const STRINGER: Self = Self(1 << 15);
    /// A function.
    pub const FUNC: Self = Self(1 << 16);
    /// A function over which `range` gives no value.
    pub const RANGE0_FUNC: Self = Self(1 << 17);
    /// A function over which `range` gives one value.
    pub const RANGE1_FUNC: Self = Self(1 << 18);
    /// A function over which `range` gives two values.
    pub const RANGE2_FUNC: Self = Self(1 << 19);

    /// These kinds and `other`.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// The kinds in both.
    #[must_use]
    pub const fn both(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Whether one kind is in both.
    #[must_use]
    pub const fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// Whether there is no kind.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// The kind of the basic type `basic`, if it has one of the kinds.
fn basic_kinds(basic: Basic) -> Kinds {
    let info = basic.info();
    [
        (Info::STRING, Kinds::STRING),
        (Info::INTEGER, Kinds::INT),
        (Info::FLOAT, Kinds::FLOAT),
        (Info::COMPLEX, Kinds::COMPLEX),
        (Info::BOOLEAN, Kinds::BOOL),
    ]
    .into_iter()
    .find(|&(flag, _)| info.any(flag))
    .map_or_default(|(_, kind)| kind)
}

/// The kinds of the type `typ`: gopls's `candKind`.
pub fn kinds_of(store: &Store, typ: TypeId) -> Kinds {
    let mut kinds = Kinds::default();
    let byte = |elem| elem == Basic::Byte.id();
    match under(store, typ).map(|u| store.types.get(u)) {
        Some(Type::Array(array)) => {
            kinds = kinds.and(Kinds::ARRAY);
            if byte(array.elem) {
                kinds = kinds.and(Kinds::BYTES);
            }
        }
        Some(Type::Slice(elem)) => {
            kinds = kinds.and(Kinds::SLICE);
            if byte(elem) {
                kinds = kinds.and(Kinds::BYTES);
            }
        }
        Some(Type::Chan(_)) => kinds = kinds.and(Kinds::CHAN),
        Some(Type::Map(_)) => kinds = kinds.and(Kinds::MAP),
        Some(Type::Pointer(elem)) => {
            kinds = kinds.and(Kinds::PTR);
            if matches!(
                under(store, elem).map(|u| store.types.get(u)),
                Some(Type::Array(_))
            ) {
                kinds = kinds.and(Kinds::ARRAY);
            }
        }
        Some(Type::Interface(_)) => kinds = kinds.and(Kinds::INTERFACE),
        Some(Type::Basic(basic)) => kinds = kinds.and(basic_kinds(basic)),
        Some(Type::Signature(_)) => {
            kinds = kinds.and(Kinds::FUNC);
            let range = match range_func_params(store, typ) {
                Some(0) => Kinds::RANGE0_FUNC,
                Some(1) => Kinds::RANGE1_FUNC,
                Some(2) => Kinds::RANGE2_FUNC,
                _ => Kinds::default(),
            };
            kinds = kinds.and(range);
        }
        _ => {}
    }
    if implements_error(store, typ) {
        kinds = kinds.and(Kinds::ERROR);
    }
    if is_stringer(store, typ) {
        kinds = kinds.and(Kinds::STRINGER);
    }
    kinds
}

/// Whether `typ` implements `error`: Go's `Implements` with the
/// interface under `error`, which is false for an invalid type.
fn implements_error(store: &Store, typ: TypeId) -> bool {
    let Some(error) = under(store, store.universe.error) else {
        return false;
    };
    valid_under(store, typ) && implements(store, typ, error)
}

/// Whether what is under `typ` is a valid type.
fn valid_under(store: &Store, typ: TypeId) -> bool {
    under(store, typ).is_some_and(|u| u != Basic::Invalid.id())
}

/// Whether `typ` has the method `String() string`: Go's `Implements`
/// with the interface `interface{ String() string }`.
fn is_stringer(store: &Store, typ: TypeId) -> bool {
    if !valid_under(store, typ) {
        return false;
    }
    let gotypes::Lookup::Found { obj, .. } =
        gotypes::lookup_field_or_method(store, typ, false, (None, "String"))
    else {
        return false;
    };
    let Some(object) = store.objects.get(obj) else {
        return false;
    };
    if !matches!(object.kind, gotypes::ObjKind::Func { .. }) {
        return false;
    }
    let Some(Type::Signature(at)) = object.typ.map(|typ| store.types.get(typ)) else {
        return false;
    };
    let signature = store.types.signature(at);
    let results = store.types.vars(signature.results);
    store.types.vars(signature.params).is_empty()
        && !signature.variadic
        && signature.tparams.is_empty()
        && results.len() == 1
        && results
            .first()
            .and_then(|&r| store.objects.get(r)?.typ)
            .is_some_and(|r| gotypes::identical(store, r, Basic::String.id()))
}

/// How many values `range` gives over a function of the type `typ`,
/// where it ranges over one: gopls's `rangeFuncParamCount`.
fn range_func_params(store: &Store, typ: TypeId) -> Option<usize> {
    let signature = signature_of(store, typ)?;
    let params = store.types.vars(signature.params);
    if !store.types.vars(signature.results).is_empty() || params.len() != 1 {
        return None;
    }
    let param = store.objects.get(*params.first()?)?.typ?;
    let yield_sig = signature_of(store, param)?;
    let results = store.types.vars(yield_sig.results);
    let result = store.objects.get(*results.first()?)?.typ?;
    (results.len() == 1 && result == Basic::Bool.id())
        .then(|| store.types.vars(yield_sig.params).len())
}

/// The function type under `typ`.
pub fn signature_of(store: &Store, typ: TypeId) -> Option<gotypes::Signature> {
    let Type::Signature(at) = store.types.get(under(store, typ)?) else {
        return None;
    };
    Some(store.types.signature(at))
}

/// Whether a type is valid as gopls's `typeIsValid` asks: a defined
/// type always, else what it is made of.
pub fn type_is_valid(store: &Store, typ: Option<TypeId>) -> bool {
    let Some(typ) = typ else {
        return true;
    };
    if matches!(store.types.get(unalias(store, typ)), Type::Named(_)) {
        return true;
    }
    let valid = |typ| type_is_valid(store, Some(typ));
    match under(store, typ).map(|u| store.types.get(u)) {
        Some(Type::Basic(basic)) => basic != Basic::Invalid,
        Some(Type::Array(array)) => valid(array.elem),
        Some(Type::Slice(elem) | Type::Pointer(elem)) => valid(elem),
        Some(Type::Map(map)) => valid(map.key) && valid(map.elem),
        Some(Type::Chan(chan)) => valid(chan.elem),
        Some(Type::Signature(at)) => {
            let signature = store.types.signature(at);
            tuple_valid(store, signature.params) && tuple_valid(store, signature.results)
        }
        Some(Type::Tuple(_)) => tuple_valid(store, Some(typ)),
        Some(Type::Struct(_) | Type::Interface(_)) => true,
        _ => false,
    }
}

/// Whether each variable of a tuple has a valid type. No tuple is valid.
fn tuple_valid(store: &Store, tuple: Option<TypeId>) -> bool {
    store
        .types
        .vars(tuple)
        .iter()
        .all(|&var| type_is_valid(store, store.objects.get(var).and_then(|o| o.typ)))
}

/// Whether `typ` is an interface with every type in its set and no type
/// parameter: gopls's `isEmptyInterface`.
pub fn is_empty_interface(store: &Store, typ: TypeId) -> bool {
    if matches!(store.types.get(typ), Type::TypeParam(_)) {
        return false;
    }
    under(store, typ).is_some_and(|u| {
        matches!(store.types.get(u), Type::Interface(_))
            && gotypes::type_set(store, u).is_some_and(gotypes::TypeSet::is_all)
    })
}

/// Whether `typ` is an untyped basic type: gopls's `isUntyped`.
pub fn is_untyped(store: &Store, typ: TypeId) -> bool {
    matches!(store.types.get(unalias(store, typ)), Type::Basic(basic) if basic.info().any(Info::UNTYPED))
}

/// Whether a slice type is under `typ`.
pub fn is_slice(store: &Store, typ: TypeId) -> bool {
    under(store, typ).is_some_and(|u| matches!(store.types.get(u), Type::Slice(_)))
}

/// The element of the slice under `typ`: gopls's `deslice`.
pub fn deslice(store: &Store, typ: TypeId) -> Option<TypeId> {
    let Type::Slice(elem) = store.types.get(under(store, typ)?) else {
        return None;
    };
    Some(elem)
}

/// Whether `typ` is a pointer: gopls's `isPointer`.
pub fn is_pointer(store: &Store, typ: TypeId) -> bool {
    matches!(store.types.get(unalias(store, typ)), Type::Pointer(_))
}

/// Whether the basic type under `typ` has the flag `info`: gopls's
/// `isBasicKind`.
pub fn is_basic_kind(store: &Store, typ: TypeId, info: Info) -> bool {
    matches!(under(store, typ).map(|u| store.types.get(u)), Some(Type::Basic(basic)) if basic.info().any(info))
}

/// Whether `typ` is no invalid type, also behind aliases.
fn not_invalid(store: &Store, typ: TypeId) -> bool {
    unalias(store, typ) != Basic::Invalid.id()
}

/// gopls's `assignableTo`: Go's `AssignableTo`, false for an invalid
/// type.
pub fn assignable_to(store: &Store, x: TypeId, to: TypeId) -> bool {
    not_invalid(store, x)
        && not_invalid(store, to)
        && crate::golang::assign::assignable(store, x, to)
}

/// gopls's `convertibleTo`: Go's `ConvertibleTo`, false for an
/// invalid type.
pub fn convertible_to(store: &Store, x: TypeId, to: TypeId) -> bool {
    not_invalid(store, x)
        && not_invalid(store, to)
        && crate::golang::assign::convertible(store, x, to)
}

/// The type `typ` points to, or `typ`: x/tools' `Unpointer`, which does
/// not look through a defined type.
pub fn unpointer(store: &Store, typ: TypeId) -> TypeId {
    if let Type::Pointer(elem) = store.types.get(unalias(store, typ)) {
        elem
    } else {
        typ
    }
}
