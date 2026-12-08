//! Times what a type checker does with types, objects and scopes, and
//! prints one line per case in the form of the `stopwatch` crate.
//!
//! A case that makes something starts with a new [`Store`], universe and
//! all, as a type check does. `store/new` is that start alone, which Go
//! pays once for a process and has no case for.
//!
//! The lines of `held/` are not times: their three numbers are the bytes
//! by which the memory of the process grew while the case was made. They
//! come first, while nothing has been given back to the allocator.
//!
//! `tools/gobench` is the same program for Go's `go/types`, with the same
//! cases and the same output.

use std::error::Error;
use std::hint::black_box;

use gosyntax::ast::Pos;
use gotypes::{
    Array, Basic, Chan, ChanDir, Len, Map, ObjId, Object, PkgId, Qualifier, ScopeId, Signature,
    Sizes, Store, Term, Type, TypeId, VarKind, add_method, comparable, identical, insert,
    lookup_parent, new_interface, new_named, new_package, new_scope, new_signature, new_struct,
    new_type_param, object_string, type_set, type_string,
};
use stopwatch::{memory, report, weigh};

/// How many things a case that makes things makes.
const COUNT: usize = 1000;

/// How many things a case of `held/` makes.
const MANY: usize = 100_000;

/// What a case answers when the store refuses something, which no case
/// expects.
const REFUSED: usize = usize::MAX;

/// `count` names that start with `prefix`.
fn texts(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|at| format!("{prefix}{at}")).collect()
}

/// A variable of `kind` and of type `typ`, in no package.
fn var(store: &mut Store, kind: VarKind, text: &str, typ: TypeId) -> ObjId {
    let name = store.names.intern(text);
    let object = Object::var(kind, Pos::NONE, None, name).of(Some(typ));
    store.objects.push(object)
}

/// A store with package `example.com/p`, and the scope of the package.
fn package() -> Option<(Store, PkgId, ScopeId)> {
    let mut store = Store::new();
    let pkg = new_package(&mut store, "example.com/p", "p");
    let scope = store.packages.get(pkg)?.scope;
    Some((store, pkg, scope))
}

/// A package that declares a variable of type `int` under each of
/// `names`.
fn declared(names: &[String]) -> Option<(Store, PkgId, ScopeId)> {
    let (mut store, pkg, scope) = package()?;
    for text in names {
        let name = store.names.intern(text);
        let object = Object::var(VarKind::Package, Pos::NONE, Some(pkg), name);
        let obj = store.objects.push(object.of(Some(Basic::Int.id())));
        insert(&mut store, scope, obj);
    }
    Some((store, pkg, scope))
}

/// `func(a int, b string) (bool, error)`.
fn signature(store: &mut Store) -> Option<TypeId> {
    let params = [
        var(store, VarKind::Param, "a", Basic::Int.id()),
        var(store, VarKind::Param, "b", Basic::String.id()),
    ];
    let error = store.universe.error;
    let results = [
        var(store, VarKind::Result, "", Basic::Bool.id()),
        var(store, VarKind::Result, "", error),
    ];
    let signature = Signature {
        params: store.types.tuple(&params),
        results: store.types.tuple(&results),
        ..Signature::EMPTY
    };
    new_signature(store, signature, &[], &[])
}

/// A struct of eight fields `f0` to `f7` of these types.
fn record(store: &mut Store, pkg: PkgId, types: [TypeId; 8]) -> Option<TypeId> {
    let mut texts = ["f0", "f1", "f2", "f3", "f4", "f5", "f6", "f7"].into_iter();
    let fields = types.map(|typ| {
        let name = store.names.intern(texts.next().unwrap_or_default());
        let field = Object::field(Pos::NONE, Some(pkg), name, false);
        store.objects.push(field.of(Some(typ)))
    });
    new_struct(store, &fields, &[])
}

/// A struct of eight fields of type `int`.
fn strukt(store: &mut Store, pkg: PkgId) -> Option<TypeId> {
    record(store, pkg, [Basic::Int.id(); 8])
}

/// A struct of seven fields of different sizes and of `last`.
fn mixed(store: &mut Store, pkg: PkgId, last: TypeId) -> Option<TypeId> {
    let int = Basic::Int.id();
    let any = store.objects.get(store.universe.any)?.typ?;
    let array = Type::Array(Array {
        elem: Basic::Int32.id(),
        len: Len::new(4),
    });
    let made = [Type::Slice(int), array, Type::Pointer(int)].map(|typ| store.types.push(typ));
    let [slice, array, pointer] = made;
    let basics = [Basic::Bool, Basic::Int64, Basic::String].map(Basic::id);
    let [bool, int64, string] = basics;
    let types = [bool, int64, string, slice, array, pointer, any, last];
    record(store, pkg, types)
}

/// Five functions `m0` to `m4` of type `sig`.
fn methods(store: &mut Store, pkg: PkgId, sig: TypeId) -> [ObjId; 5] {
    ["m0", "m1", "m2", "m3", "m4"].map(|text| {
        let name = store.names.intern(text);
        let func = Object::func(Pos::NONE, Some(pkg), name);
        store.objects.push(func.of(Some(sig)))
    })
}

/// The defined type `text` over `int` with five methods.
fn named(store: &mut Store, pkg: PkgId, text: &str, sig: TypeId) -> Option<TypeId> {
    let name = store.names.intern(text);
    let obj = store
        .objects
        .push(Object::type_name(Pos::NONE, Some(pkg), name));
    let typ = new_named(store, obj, Some(Basic::Int.id()), &[])?;
    for method in methods(store, pkg, sig) {
        add_method(store, typ, method);
    }
    Some(typ)
}

/// `count` times a map, a pointer to it, a slice of those, an array of
/// those and a channel of those. The answer is how many types were made.
fn composites(count: usize) -> usize {
    let mut store = Store::new();
    let before = store.types.len();
    for at in 0..count {
        let map = store.types.push(Type::Map(Map {
            key: Basic::String.id(),
            elem: Basic::Int.id(),
        }));
        let pointer = store.types.push(Type::Pointer(map));
        let slice = store.types.push(Type::Slice(pointer));
        let len = Len::new(i64::try_from(at).unwrap_or(0));
        let array = store.types.push(Type::Array(Array { elem: slice, len }));
        store.types.push(Type::Chan(Chan {
            dir: ChanDir::SendRecv,
            elem: array,
        }));
    }
    store.types.len() - before
}

/// How many of `count` things `make` made in a new package.
fn made(count: usize, make: impl Fn(&mut Store, PkgId) -> Option<TypeId>) -> usize {
    let Some((mut store, pkg, _)) = package() else {
        return REFUSED;
    };
    (0..count)
        .filter(|_| make(&mut store, pkg).is_some())
        .count()
}

/// `count` defined types with five methods each.
fn defined(names: &[String]) -> usize {
    let Some((mut store, pkg, _)) = package() else {
        return REFUSED;
    };
    let sig = new_signature(&mut store, Signature::EMPTY, &[], &[]);
    let made = |text: &String| named(&mut store, pkg, text, sig?);
    names.iter().filter_map(made).count()
}

/// The cases that make things.
fn making(names: &[String]) -> Result<(), Box<dyn Error>> {
    report("store/new", || Store::new().objects.len())?;
    report("declare/1000", || {
        declared(black_box(names)).map_or(REFUSED, |(store, _, scope)| store.scopes.len(scope))
    })?;
    report("types/make", || composites(black_box(COUNT)))?;
    report("signature/make", || {
        made(black_box(COUNT), |store, _| signature(store))
    })?;
    report("struct/make", || made(black_box(COUNT), strukt))?;
    report("named/make", || defined(black_box(names)))?;
    Ok(())
}

/// How many of `texts` the nearest scope from `scope` outwards has.
fn found(store: &Store, scope: ScopeId, texts: &[String]) -> usize {
    let has = |text: &&String| {
        let name = store.names.find(text);
        name.is_some_and(|name| lookup_parent(store, scope, name, Pos::NONE).is_some())
    };
    texts.iter().filter(has).count()
}

/// The names a function body asks for: every other one is declared in the
/// package and the rest are predeclared.
fn asked(names: &[String]) -> Vec<String> {
    let universe = [
        "int", "string", "len", "true", "nil", "error", "append", "bool",
    ];
    let pick = |(at, text): (usize, &String)| {
        let predeclared = universe.get(at / 2 % universe.len());
        match predeclared {
            Some(&predeclared) if at % 2 == 1 => predeclared.to_owned(),
            _ => text.clone(),
        }
    };
    names.iter().enumerate().map(pick).collect()
}

/// The cases that look names up.
fn looking(names: &[String]) -> Result<(), Box<dyn Error>> {
    let (mut store, _, scope) = declared(names).ok_or("the store is full")?;
    let others = texts("other", names.len());
    let direct = |texts: &[String]| {
        let has = |text: &&String| {
            let name = store.names.find(text);
            name.is_some_and(|name| store.scopes.lookup(scope, name).is_some())
        };
        texts.iter().filter(has).count()
    };
    report("lookup/hit", || direct(black_box(names)))?;
    report("lookup/miss", || direct(black_box(&others)))?;
    let mut inner = scope;
    for _ in 0..4 {
        inner = new_scope(&mut store, Some(inner), [Pos::NONE; 2]);
    }
    let mixed = asked(names);
    report("lookup/parent", || found(&store, inner, black_box(&mixed)))?;
    Ok(())
}

/// `depth` pointers around `int`.
fn deep(store: &mut Store, depth: usize) -> TypeId {
    (0..depth).fold(Basic::Int.id(), |inner, _| {
        store.types.push(Type::Pointer(inner))
    })
}

/// The object that declares the defined type `typ`.
fn type_name(store: &Store, typ: TypeId) -> Option<ObjId> {
    let Type::Named(at) = store.types.get(typ) else {
        return None;
    };
    Some(store.types.named(at)?.obj)
}

/// The cases that write a type or an object.
fn writing() -> Result<(), Box<dyn Error>> {
    let (mut store, pkg, scope) = declared(&texts("name", 1)).ok_or("the store is full")?;
    let sig = signature(&mut store).ok_or("no signature")?;
    let defined = named(&mut store, pkg, "T", sig).ok_or("no defined type")?;
    let declares = type_name(&store, defined).ok_or("no type name")?;
    insert(&mut store, scope, declares);
    let pointer = store.types.push(Type::Pointer(defined));
    let map = Map {
        key: Basic::String.id(),
        elem: store.types.push(Type::Slice(pointer)),
    };
    let plain = new_signature(&mut store, Signature::EMPTY, &[], &[]).ok_or("no signature")?;
    let five = methods(&mut store, pkg, plain);
    let func = methods(&mut store, pkg, sig).first().copied();
    let types = [
        ("text/basic", Some(Basic::Int.id())),
        ("text/map", Some(store.types.push(Type::Map(map)))),
        ("text/signature", Some(sig)),
        ("text/struct", strukt(&mut store, pkg)),
        ("text/interface", new_interface(&mut store, &five, &[])),
        ("text/named", Some(defined)),
        ("text/deep", Some(deep(&mut store, COUNT))),
    ];
    for (name, typ) in types {
        let typ = Some(typ.ok_or("no type")?);
        report(name, || {
            type_string(&store, black_box(typ), Qualifier::Path).len()
        })?;
    }
    let objects = [
        ("object/var", store.scopes.objects(scope).next()),
        ("object/func", func),
        ("object/type", Some(declares)),
    ];
    for (name, obj) in objects {
        let obj = obj.ok_or("no object")?;
        report(name, || {
            object_string(&store, black_box(obj), Qualifier::Path).len()
        })?;
    }
    Ok(())
}

/// The function type `func[S ~[]E, E any](s S) E`.
fn generic(store: &mut Store, pkg: PkgId) -> Option<TypeId> {
    let type_name = |store: &mut Store, text| {
        let name = store.names.intern(text);
        let obj = Object::type_name(Pos::NONE, Some(pkg), name);
        store.objects.push(obj)
    };
    let any = store.objects.get(store.universe.any)?.typ;
    let obj = type_name(store, "E");
    let elem = new_type_param(store, obj, any)?;
    let slice = store.types.push(Type::Slice(elem));
    let union = store.types.union(&[Term {
        tilde: true,
        typ: slice,
    }]);
    let obj = type_name(store, "S");
    let slices = new_type_param(store, obj, Some(union))?;
    let param = var(store, VarKind::Param, "s", slices);
    let result = var(store, VarKind::Result, "", elem);
    let signature = Signature {
        params: store.types.tuple(&[param]),
        results: store.types.tuple(&[result]),
        ..Signature::EMPTY
    };
    new_signature(store, signature, &[], &[slices, elem])
}

/// An interface of the five methods and of `error`, limited to the
/// types under `int` and `string`: its type set is computed from three
/// parts.
fn limited(store: &mut Store, pkg: PkgId) -> Option<TypeId> {
    let plain = new_signature(store, Signature::EMPTY, &[], &[])?;
    let five = methods(store, pkg, plain);
    let terms = [Basic::Int, Basic::String].map(|basic| Term {
        tilde: true,
        typ: basic.id(),
    });
    let union = store.types.union(&terms);
    let error = store.universe.error;
    let interface = new_interface(store, &five, &[error, union])?;
    type_set(store, interface).map(|_| interface)
}

/// What makes one type of a kind.
type Make<'a> = &'a mut dyn FnMut(&mut Store) -> Option<TypeId>;

/// Compares two types of each kind that were made the same way.
fn comparing() -> Result<(), Box<dyn Error>> {
    let (mut store, pkg, _) = package().ok_or("the store is full")?;
    let plain = new_signature(&mut store, Signature::EMPTY, &[], &[]).ok_or("no signature")?;
    let mut twice = |make: Make<'_>| {
        let (first, second) = (make(&mut store), make(&mut store));
        first.zip(second).ok_or("no type")
    };
    let pairs = [
        ("same/struct", twice(&mut |store| strukt(store, pkg))?),
        ("same/signature", twice(&mut signature)?),
        (
            "same/interface",
            twice(&mut |store| {
                let five = methods(store, pkg, plain);
                new_interface(store, &five, &[])
            })?,
        ),
        ("same/generic", twice(&mut |store| generic(store, pkg))?),
        ("same/deep", twice(&mut |store| Some(deep(store, COUNT)))?),
    ];
    for (name, (first, second)) in pairs {
        report(name, || {
            usize::from(identical(&store, black_box(first), black_box(second)))
        })?;
    }
    let fields = strukt(&mut store, pkg).ok_or("no struct")?;
    report("comparable/struct", || {
        usize::from(comparable(&store, black_box(fields)))
    })?;
    report("sets/compute", || made(black_box(COUNT), limited))?;
    Ok(())
}

/// Prints by how much the memory of the process grows while `make` makes
/// its store. Prints nothing where the system does not report it.
fn held(name: &str, make: impl FnOnce() -> Option<(Store, usize)>) -> Result<(), Box<dyn Error>> {
    let before = memory("VmRSS:");
    let (store, work) = make().ok_or("the store is full")?;
    let after = memory("VmRSS:");
    black_box(&store);
    if let Some((before, after)) = before.zip(after) {
        weigh(name, after.saturating_sub(before), work)?;
    }
    Ok(())
}

/// The cases of `held/`.
fn holding() -> Result<(), Box<dyn Error>> {
    let names = texts("name", MANY);
    held("held/declare", || {
        let (store, _, scope) = declared(&names)?;
        let work = store.scopes.len(scope);
        Some((store, work))
    })?;
    held("held/signature", || {
        let mut store = Store::new();
        let work = (0..MANY)
            .filter(|_| signature(&mut store).is_some())
            .count();
        Some((store, work))
    })
}

/// A size as the work of a case.
fn bytes(answer: Option<i64>) -> usize {
    let size = answer.and_then(|size| usize::try_from(size).ok());
    size.unwrap_or(REFUSED)
}

/// The defined type `N` over `under`.
fn wrapped(store: &mut Store, pkg: PkgId, under: TypeId) -> Option<TypeId> {
    let name = store.names.intern("N");
    let obj = Object::type_name(Pos::NONE, Some(pkg), name);
    let obj = store.objects.push(obj);
    new_named(store, obj, Some(under), &[])
}

/// The cases that measure a type: a struct of eight `int`, one of
/// fields of different sizes, that one four deep in its last field, and
/// the same with a defined type at each level.
fn measuring() -> Result<(), Box<dyn Error>> {
    let (mut store, pkg, _) = package().ok_or("the store is full")?;
    let ints = strukt(&mut store, pkg).ok_or("no struct")?;
    let flat = mixed(&mut store, pkg, Basic::Int8.id()).ok_or("no struct")?;
    let nested = (0..3).try_fold(flat, |inner, _| mixed(&mut store, pkg, inner));
    let nested = nested.ok_or("no struct")?;
    let defined = (0..3).try_fold(flat, |inner, _| {
        let inner = wrapped(&mut store, pkg, inner)?;
        mixed(&mut store, pkg, inner)
    });
    let defined = defined.ok_or("no defined type")?;
    let (store, sizes) = (&store, Sizes::DEFAULT);
    let cases = [
        ("size/struct", ints),
        ("size/mixed", flat),
        ("size/nested", nested),
        ("size/defined", defined),
    ];
    for (name, typ) in cases {
        report(name, || bytes(sizes.sizeof(store, black_box(typ))))?;
    }
    report("size/align", || {
        bytes(sizes.alignof(store, black_box(nested)))
    })?;
    let Type::Struct(outer) = store.types.get(nested) else {
        return Err("no struct".into());
    };
    let fields = outer.fields.of(&store.types.pools().objs);
    report("size/offsets", || {
        let offsets = sizes.offsetsof(store, black_box(fields));
        bytes(offsets.and_then(|offsets| offsets.last().copied()))
    })?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    holding()?;
    let names = texts("name", COUNT);
    making(&names)?;
    looking(&names)?;
    writing()?;
    comparing()?;
    measuring()
}
