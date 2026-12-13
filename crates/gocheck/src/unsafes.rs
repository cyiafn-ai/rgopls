//! Calls of the functions of package `unsafe`: their part of Go's
//! `builtin` of `builtins.go`, and `hasVarSize`.

use goconstant::make_int64;
use gosyntax::ast::{ExprId, unparen};
use gotypes::{
    Basic, Builtin, Lookup, ObjId, ObjKind, Object, SelectionKind, Store, Type, TypeId,
    is_empty_array, is_endless, settled, unalias, unpack,
};

use crate::ask::{common_under, lookup_field_or_method};
use crate::assign::assignment;
use crate::built::{Built, Unchecked, kind};
use crate::builtins::{INVALID_ARG, Site, record_builtin, under_of_plain};
use crate::checker::Checker;
use crate::code::Code;
use crate::cycles::{Member, on_the_path};
use crate::decl::decl_of;
use crate::expr::expr;
use crate::ident::use_expr;
use crate::index::{IndexRule, is_valid_index};
use crate::operand::{Mode, Operand, expr_text, operand_text, type_text};
use crate::report::{error, span, span_of};
use crate::resolve::ident_text;
use crate::selector::{Found, id_of, record_selection};
use crate::version::Since;

/// The rule for an argument that says how many, with the code of its
/// function.
const fn length(code: Code, negative: bool) -> IndexRule {
    IndexRule {
        code,
        what: "length",
        negative,
    }
}

/// The second argument of the call as a length, or none after Go's
/// error for one that is none.
fn second(check: &mut Checker<'_>, call: &Site<'_>, length: IndexRule) -> Option<Operand> {
    let mut y = call.args.get(1)?.clone();
    is_valid_index(check, &mut y, length).then_some(y)
}

/// The type `*byte`.
fn byte_pointer(check: &mut Checker<'_>) -> TypeId {
    check.store.types.push(Type::Pointer(Basic::Byte.id()))
}

/// `unsafe.Add(ptr, len)`.
pub fn add(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    check.verify_version(span(check, call.call.fun), Since::Go1_17, "unsafe.Add");
    let pointer = Basic::UnsafePointer.id();
    assignment(check, x, Some(pointer), "argument to unsafe.Add");
    if !x.is_valid() {
        return false;
    }
    let Some(y) = second(check, call, length(Code::InvalidUnsafeAdd, true)) else {
        return false;
    };
    x.mode = Mode::Value;
    x.typ = pointer;
    record_builtin(check, call.call.fun, Some(pointer), &[pointer, y.typ]);
    true
}

/// `unsafe.Alignof(x)` and `unsafe.Sizeof(x)`: a constant, unless the
/// size of the type is not one.
pub fn size(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    let aligns = call.id == Builtin::Alignof;
    let context = if aligns {
        "argument to unsafe.Alignof"
    } else {
        "argument to unsafe.Sizeof"
    };
    assignment(check, x, None, context);
    if !x.is_valid() {
        return false;
    }
    let uintptr = Basic::Uintptr.id();
    if has_var_size(check, x.typ) {
        x.mode = Mode::Value;
        record_builtin(check, call.call.fun, Some(uintptr), &[x.typ]);
    } else {
        let Some(bytes) = measured(check, x.typ, aligns) else {
            return false;
        };
        if bytes < 0 {
            return too_large(check, x);
        }
        x.mode = Mode::Constant;
        x.val = make_int64(bytes);
    }
    x.typ = uintptr;
    true
}

/// The alignment of the type `typ`, or its size. None for a type that
/// Go measures until its stack overflows: the check is given up.
fn measured(check: &mut Checker<'_>, typ: TypeId, aligns: bool) -> Option<i64> {
    if check.store.recursive {
        if !aligns && settled(check.store, |store| is_empty_array(store, typ)) {
            return Some(0);
        }
        if never_measured(check, typ) {
            return None;
        }
    }
    let sizes = check.conf.sizes;
    let measure = |store: &Store| {
        if aligns {
            sizes.alignof(store, typ).unwrap_or(1)
        } else {
            sizes.sizeof(store, typ).unwrap_or(0)
        }
    };
    Some(settled(check.store, measure))
}

/// Whether a value of the type `typ` holds a value of a type that
/// holds itself: Go asks for the size of each without end, and the
/// check is given up as where Go's stack overflows.
fn never_measured(check: &mut Checker<'_>, typ: TypeId) -> bool {
    let endless = settled(check.store, |store| is_endless(store, typ));
    if endless {
        check.decline(Unchecked::Deep);
    }
    endless
}

/// Go's error for a value whose type takes more bytes than a number
/// holds.
fn too_large(check: &mut Checker<'_>, x: &Operand) -> bool {
    let msg = format!("{} is too large", operand_text(check, x));
    error(check, span_of(check, x), Code::TypeTooLarge, msg);
    false
}

/// `unsafe.Offsetof(x.f)`: the argument is not checked as a value,
/// only what the field is selected from.
pub fn offsetof(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    let Some(&arg) = call.written.first() else {
        return false;
    };
    let inner = unparen(check.tree(), arg);
    let Built::Selector(id) = kind(inner) else {
        let msg = format!(
            "{INVALID_ARG}{} is not a selector expression",
            expr_text(check, Some(arg))
        );
        error(check, span(check, arg), Code::BadOffsetofSyntax, msg);
        use_expr(check, arg, false);
        return false;
    };
    let selx = check.tree().get(id);
    expr(check, x, selx.x);
    if !x.is_valid() {
        return false;
    }
    let base = deref_struct_ptr(check, x.typ);
    let sel = ident_text(check, selx.sel);
    let wanted = (Some(check.pkg), sel);
    let Lookup::Found {
        obj,
        index,
        indirect,
    } = lookup_field_or_method(check, base, false, wanted)
    else {
        let typ = type_text(check, base);
        let msg = format!("{INVALID_ARG}{typ} has no single field {sel}");
        error(check, span_of(check, x), Code::MissingFieldOrMethod, msg);
        return false;
    };
    let field = check.store.objects.get(obj);
    let is_var = |field: &&Object| matches!(field.kind, ObjKind::Var { .. });
    let Some(typ) = field.filter(is_var).map(|field| field.typ) else {
        let msg = format!(
            "{INVALID_ARG}{} is a method value",
            expr_text(check, Some(arg))
        );
        error(check, span(check, arg), Code::InvalidOffsetof, msg);
        return false;
    };
    if indirect {
        let typ = type_text(check, base);
        let msg = format!("{INVALID_ARG}field {sel} is embedded via a pointer in {typ}");
        error(check, span_of(check, x), Code::InvalidOffsetof, msg);
        return false;
    }
    let typ = typ.unwrap_or(Basic::Invalid.id());
    let found = Found {
        obj,
        index,
        indirect,
    };
    offset_found(check, x, call, (inner, base, typ, found))
}

/// The end of [`offsetof`] for the field `found` of type `typ` in
/// `base`: what is noted of the selector, and the offset.
fn offset_found(
    check: &mut Checker<'_>,
    x: &mut Operand,
    call: &Site<'_>,
    (inner, base, typ, found): (ExprId, TypeId, TypeId, Found),
) -> bool {
    let way: Vec<u32> = found.index.as_slice().to_vec();
    record_selection(check, id_of(inner), SelectionKind::FieldVal, (base, found));
    let mode = if x.mode == Mode::Variable {
        Mode::Variable
    } else {
        Mode::Value
    };
    if let Some(info) = check.found() {
        info.record(inner, mode, typ, None);
    }
    let uintptr = Basic::Uintptr.id();
    if has_var_size(check, base) {
        x.mode = Mode::Value;
        record_builtin(check, call.call.fun, Some(uintptr), &[typ]);
    } else {
        let Some(offset) = offset_of(check, base, &way) else {
            return too_large(check, x);
        };
        x.mode = Mode::Constant;
        x.val = make_int64(offset);
    }
    x.typ = uintptr;
    true
}

/// What a pointer to a struct points to, and any other type itself:
/// Go's `derefStructPtr`.
fn deref_struct_ptr(check: &mut Checker<'_>, typ: TypeId) -> TypeId {
    if let Some(Type::Pointer(base)) = under_of_plain(check, typ)
        && let Some(Type::Struct(_)) = under_of_plain(check, base)
    {
        return base;
    }
    typ
}

/// How many bytes into a value of the struct type `typ` the field at
/// the end of the way `index` starts, or none for a struct that is
/// too large: Go's `offsetof`.
fn offset_of(check: &mut Checker<'_>, mut typ: TypeId, index: &[u32]) -> Option<i64> {
    let mut offset: i64 = 0;
    for &at in index {
        let Some(Type::Struct(strukt)) = under_of_plain(check, typ) else {
            break;
        };
        if check.store.recursive && never_measured(check, typ) {
            return None;
        }
        let sizes = check.conf.sizes;
        let offsets = settled(check.store, |store| {
            sizes.offsetsof(store, strukt.fields.of(&store.types.pools().objs))
        })?;
        let store = &*check.store;
        let fields = strukt.fields.of(&store.types.pools().objs);
        let at = usize::try_from(at).ok()?;
        let step = offsets.get(at).copied().filter(|&step| step >= 0)?;
        offset = offset.checked_add(step)?;
        let field = fields.get(at).and_then(|&field| store.objects.get(field));
        typ = field.and_then(|field| field.typ)?;
    }
    Some(offset)
}

/// `unsafe.Slice(ptr, len)`.
pub fn slice(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    check.verify_version(span(check, call.call.fun), Since::Go1_17, "unsafe.Slice");
    let pointer = common_under(check.store, x.typ);
    let store = &*check.store;
    let base = pointer.and_then(|under| {
        if let Type::Pointer(base) = store.types.get(under) {
            Some(base)
        } else {
            None
        }
    });
    let (Some(pointer), Some(base)) = (pointer, base) else {
        let msg = format!("{INVALID_ARG}{} is not a pointer", operand_text(check, x));
        error(check, span_of(check, x), Code::InvalidUnsafeSlice, msg);
        return false;
    };
    let Some(y) = second(check, call, length(Code::InvalidUnsafeSlice, false)) else {
        return false;
    };
    x.mode = Mode::Value;
    x.typ = check.store.types.push(Type::Slice(base));
    record_builtin(check, call.call.fun, Some(x.typ), &[pointer, y.typ]);
    true
}

/// `unsafe.SliceData(slice)`.
pub fn slice_data(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    let fun = span(check, call.call.fun);
    check.verify_version(fun, Since::Go1_20, "unsafe.SliceData");
    let slice = common_under(check.store, x.typ);
    let store = &*check.store;
    let elem = slice.and_then(|under| {
        if let Type::Slice(elem) = store.types.get(under) {
            Some(elem)
        } else {
            None
        }
    });
    let (Some(slice), Some(elem)) = (slice, elem) else {
        let msg = format!("{INVALID_ARG}{} is not a slice", operand_text(check, x));
        error(check, span_of(check, x), Code::InvalidUnsafeSliceData, msg);
        return false;
    };
    x.mode = Mode::Value;
    x.typ = check.store.types.push(Type::Pointer(elem));
    record_builtin(check, call.call.fun, Some(x.typ), &[slice]);
    true
}

/// `unsafe.String(ptr, len)`.
pub fn string(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    check.verify_version(span(check, call.call.fun), Since::Go1_20, "unsafe.String");
    let bytes = byte_pointer(check);
    assignment(check, x, Some(bytes), "argument to unsafe.String");
    if !x.is_valid() {
        return false;
    }
    let Some(y) = second(check, call, length(Code::InvalidUnsafeString, false)) else {
        return false;
    };
    x.mode = Mode::Value;
    x.typ = Basic::String.id();
    let bytes = byte_pointer(check);
    record_builtin(check, call.call.fun, Some(x.typ), &[bytes, y.typ]);
    true
}

/// `unsafe.StringData(str)`.
pub fn string_data(check: &mut Checker<'_>, x: &mut Operand, call: &Site<'_>) -> bool {
    let fun = span(check, call.call.fun);
    check.verify_version(fun, Since::Go1_20, "unsafe.StringData");
    let string = Basic::String.id();
    assignment(check, x, Some(string), "argument to unsafe.StringData");
    if !x.is_valid() {
        return false;
    }
    x.mode = Mode::Value;
    x.typ = byte_pointer(check);
    record_builtin(check, call.call.fun, Some(x.typ), &[string]);
    true
}

/// Whether the size of the type `typ` is not constant: it is being
/// declared still, which is reported as a cycle. Go's `hasVarSize`,
/// which also says so of a type with a type parameter.
///
/// Go keeps the answer with each defined type on the way, and so does
/// the store: another package is given the answer of this one.
fn has_var_size(check: &mut Checker<'_>, typ: TypeId) -> bool {
    walked(check, typ, &mut Vec::new())
}

/// [`has_var_size`] with the defined types that are being looked
/// into, `steps`: Go puts them on the path of the declarations. An
/// instance is there under a name of its own, so the declaration of
/// its generic type does not count for it, and it is unpacked before
/// its right-hand side is read.
fn walked(check: &mut Checker<'_>, typ: TypeId, steps: &mut Vec<Member>) -> bool {
    let typ = unalias(check.store, typ);
    match check.store.types.get(typ) {
        Type::Named(at) => {
            if let Some(&known) = check.store.var_sizes.get(&typ) {
                return known;
            }
            let (Some(named), Some(member)) = (check.store.types.named(at), Member::of(check, typ))
            else {
                return false;
            };
            let obj = named.obj;
            let decl = match member {
                Member::Decl(obj) => decl_of(check, obj),
                Member::Instance(_) => None,
            };
            if on_the_path(check, (member, decl), steps) {
                return true;
            }
            let mark = |check: &mut Checker<'_>, on: bool| {
                if let Some(decl) = decl.and_then(|decl| check.decls.get_mut(decl)) {
                    decl.on_path = on;
                }
            };
            mark(check, true);
            steps.push(member);
            unpack(check.store, typ);
            let rhs = check.store.types.named(at).and_then(|named| named.rhs);
            let varies = rhs.is_some_and(|rhs| walked(check, rhs, steps)) || is_simd(check, obj);
            steps.pop();
            mark(check, false);
            check.store.var_sizes.entry(typ).or_insert(varies);
            varies
        }
        Type::Array(array) => walked(check, array.elem, steps),
        Type::Struct(strukt) => {
            let fields = strukt.fields.of(&check.store.types.pools().objs).to_vec();
            let typ = |check: &Checker<'_>, field| check.store.objects.get(field)?.typ;
            fields
                .into_iter()
                .any(|field| typ(check, field).is_some_and(|typ| walked(check, typ, steps)))
        }
        Type::TypeParam(_) => true,
        Type::Basic(_)
        | Type::Slice(_)
        | Type::Pointer(_)
        | Type::Map(_)
        | Type::Chan(_)
        | Type::Tuple(_)
        | Type::Union(_)
        | Type::Signature(_)
        | Type::Interface(_)
        | Type::Alias(_) => false,
    }
}

/// Whether `obj` is the type `_simd` of package `simd`, whose size
/// the compiler decides: the special case of Go's `hasVarSize`.
fn is_simd(check: &Checker<'_>, obj: ObjId) -> bool {
    let store = &*check.store;
    let Some(object) = store.objects.get(obj) else {
        return false;
    };
    let package = object.pkg.and_then(|pkg| store.packages.get(pkg));
    package.is_some_and(|package| store.names.get(package.path) == "simd")
        && store.names.get(object.name) == "_simd"
}
