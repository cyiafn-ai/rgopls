//! The size, waste, size class and offset gopls shows at the
//! declaration of a field or a type: gopls's `computeSizeOffsetInfo`
//! and `sizeClass`, and x/tools' `typeparams.Free`.

use std::collections::HashMap;

use gotypes::{ObjId, ObjKind, Sizes, Store, Type, TypeId};

/// Whether `typ` has a type parameter that it does not bind itself, so
/// that its size cannot be computed: x/tools' `Free.Has`.
///
/// An interface is asked about its methods only: the types of its
/// terms matter only for a constraint, which no field or type that has
/// a size is.
fn free(store: &Store, typ: TypeId, seen: &mut HashMap<TypeId, bool>) -> bool {
    if let Some(&known) = seen.get(&typ) {
        return known;
    }
    seen.insert(typ, false);
    let found = free_below(store, typ, seen);
    seen.insert(typ, found);
    found
}

/// Whether `typ` has a type parameter that it does not bind itself:
/// x/tools' `Free.Has`, as `free` asks it.
pub fn has_free(store: &Store, typ: TypeId) -> bool {
    free(store, typ, &mut HashMap::new())
}

/// [`free`] for what is inside `typ`.
fn free_below(store: &Store, typ: TypeId, seen: &mut HashMap<TypeId, bool>) -> bool {
    let objs = |list: gotypes::List<ObjId>| list.of(&store.types.pools().objs).to_vec();
    let of_objs = |ids: Vec<ObjId>, seen: &mut HashMap<TypeId, bool>| {
        ids.into_iter().any(|id| {
            let typ = store.objects.get(id).and_then(|object| object.typ);
            typ.is_some_and(|typ| free(store, typ, seen))
        })
    };
    match store.types.get(typ) {
        Type::Basic(_) | Type::Union(_) => false,
        Type::TypeParam(_) => true,
        Type::Array(array) => free(store, array.elem, seen),
        Type::Slice(elem) | Type::Pointer(elem) => free(store, elem, seen),
        Type::Chan(chan) => free(store, chan.elem, seen),
        Type::Map(map) => free(store, map.key, seen) || free(store, map.elem, seen),
        Type::Tuple(vars) => of_objs(objs(vars), seen),
        Type::Struct(strukt) => of_objs(objs(strukt.fields), seen),
        Type::Signature(at) => {
            let signature = store.types.signature(at);
            [signature.params, signature.results]
                .into_iter()
                .flatten()
                .any(|tuple| free(store, tuple, seen))
        }
        Type::Interface(_) => {
            let methods = gotypes::type_set(store, typ).map_or_else(Vec::new, |set| {
                set.methods.iter().map(|method| method.obj).collect()
            });
            of_objs(methods, seen)
        }
        Type::Named(at) => {
            let Some(named) = store.types.named_at(at) else {
                return false;
            };
            if !named.tparams.is_empty() {
                // An uninstantiated generic type.
                return true;
            }
            let instance = named.inst.and_then(|inst| store.instances.get(inst));
            let args = instance.map_or(&[][..], |instance| {
                instance.targs.of(&store.types.pools().types)
            });
            args.iter().any(|&arg| free(store, arg, seen))
                || gotypes::under(store, typ).is_some_and(|under| free(store, under, seen))
        }
        Type::Alias(at) => {
            let Some(alias) = store.types.alias(at) else {
                return false;
            };
            if alias.tparams.count() > alias.targs.count() {
                return true;
            }
            free(store, gotypes::unalias(store, typ), seen)
        }
    }
}

/// gopls's `sizeClass`: the size of the block Go's allocator gives a
/// byte slice of `size` bytes, or none above 64 KiB.
fn size_class(size: i64) -> Option<i64> {
    // Go's runtime/sizeclasses.go: the classes of small objects.
    const CLASSES: [i64; 67] = [
        0, 8, 16, 24, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240, 256, 288,
        320, 352, 384, 416, 448, 480, 512, 576, 640, 704, 768, 896, 1024, 1152, 1280, 1408, 1536,
        1792, 2048, 2304, 2688, 3072, 3200, 3456, 4096, 4864, 5376, 6144, 6528, 6784, 6912, 8192,
        9472, 9728, 10240, 10880, 12288, 13568, 14336, 16384, 18432, 19072, 20480, 21760, 24576,
        27264, 28672,
    ];
    const LARGEST: i64 = 32768;
    const PAGE: i64 = 8192;
    if size > 1 << 16 {
        return None;
    }
    if size > LARGEST {
        return Some((size + PAGE - 1) / PAGE * PAGE);
    }
    let at = CLASSES.partition_point(|&class| class < size);
    Some(CLASSES.get(at).copied().unwrap_or(LARGEST))
}

/// How gopls writes a size or an offset.
fn format(x: i64) -> String {
    if x < 10 {
        x.to_string()
    } else {
        format!("{x} ({x:#x})")
    }
}

/// How much of `size`, the size of the type name `obj`, its struct
/// wastes, in percent: what the fields leave out when gopls sorts them
/// from the largest down with Go's sort and lays them out again.
fn wasted(store: &Store, sizes: Sizes, obj: ObjId, size: i64) -> Option<i64> {
    let object = store.objects.get(obj)?;
    if !matches!(object.kind, ObjKind::TypeName) || size <= 0 {
        return None;
    }
    let under = gotypes::under(store, object.typ?)?;
    let Type::Struct(strukt) = store.types.get(under) else {
        return None;
    };
    let fields = strukt.fields.of(&store.types.pools().objs);
    let mut by_size = fields
        .iter()
        .map(|&field| Some((field, sizes.sizeof(store, store.objects.get(field)?.typ?)?)))
        .collect::<Option<Vec<_>>>()?;
    gosort::sort_by(&mut by_size, |a, b| a.1 > b.1);
    let &(_, last) = by_size.last()?;
    let sorted: Vec<ObjId> = by_size.into_iter().map(|(field, _)| field).collect();
    let compact = sizes.offsetsof(store, &sorted)?.last()? + last;
    Some(100 * (size - compact) / size)
}

/// What gopls appends to the signature of the field or type `obj`
/// at its declaration, after `// `, or nothing. `fields` are the
/// fields of the innermost struct type around the declaration, for a
/// field.
#[must_use]
pub fn size_offset(store: &Store, sizes: Sizes, obj: ObjId, fields: &[ObjId]) -> String {
    let Some(object) = store.objects.get(obj) else {
        return String::new();
    };
    let mut seen = HashMap::new();
    let mut out = String::new();
    let typ = object.typ.filter(|&typ| !free(store, typ, &mut seen));
    if let Some(size) = typ.and_then(|typ| sizes.sizeof(store, typ)) {
        out.push_str("size=");
        out.push_str(&format(size));
        if let Some(wasted) = wasted(store, sizes, obj, size).filter(|&wasted| wasted >= 20) {
            out.push_str(" (");
            out.push_str(&wasted.to_string());
            out.push_str("% wasted)");
        }
        if let Some(class) = size_class(size).filter(|&class| class > size) {
            out.push_str(", class=");
            out.push_str(&format(class));
        }
    }
    let mut before = Vec::new();
    for &field in fields {
        let typ = store.objects.get(field).and_then(|object| object.typ);
        if typ.is_none_or(|typ| free(store, typ, &mut seen)) {
            break;
        }
        before.push(field);
        if field != obj {
            continue;
        }
        if let Some(&offset) = sizes
            .offsetsof(store, &before)
            .as_deref()
            .and_then(<[i64]>::last)
        {
            if !out.is_empty() {
                out.push_str(", ");
            }
            out.push_str("offset=");
            out.push_str(&format(offset));
        }
        break;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::size_class;

    #[test]
    fn size_classes_are_those_of_go() {
        // cap(bytes.Clone(make([]byte, n))) with Go 1.27 on linux/amd64.
        for (size, class) in SIZE_CLASSES {
            assert_eq!(size_class(size), class, "{size}");
        }
    }

    /// Sizes and what Go answers.
    type Case = (i64, Option<i64>);

    const SIZE_CLASSES: [Case; 12] = [
        (0, Some(0)),
        (1, Some(8)),
        (9, Some(16)),
        (33, Some(48)),
        (1025, Some(1152)),
        (28672, Some(28672)),
        (28673, Some(32768)),
        (32768, Some(32768)),
        (32769, Some(40960)),
        (65535, Some(65536)),
        (65536, Some(65536)),
        (65537, None),
    ];
}
