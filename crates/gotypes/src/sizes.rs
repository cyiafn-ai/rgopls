//! The sizes and alignments of types: Go's `sizes.go`, `gcsizes.go` and
//! `gccgosizes.go`.

use crate::basic::{Basic, Info};
use crate::compare::{Compare, In};
use crate::declare::{name, path};
use crate::id::{ObjId, TypeId};
use crate::predicates::is_type_param;
use crate::store::Store;
use crate::types::{Len, Type};
use crate::under::as_named;

/// The underlying type of the declared type `typ`, and whether Go
/// panics when it asks for it.
///
/// It is a call of its own so that the types that are not declared,
/// which are most, do not pay for the room it needs.
#[inline(never)]
fn behind(store: &Store, typ: TypeId) -> (Option<TypeId>, bool) {
    let cx = Compare::new(store);
    let under = cx.under(In::plain(typ));
    (under.map(|under| under.typ), cx.broken())
}

/// What the type `typ` is made of: the type itself, or what is under
/// a declared one, which is not a type parameter.
fn made_of(store: &Store, typ: TypeId) -> Option<Type> {
    let node = store.types.get(typ);
    if !matches!(node, Type::Named(_) | Type::Alias(_)) {
        return Some(node);
    }
    if is_type_param(store, typ) {
        return None;
    }
    behind(store, typ).0.map(|under| store.types.get(under))
}

/// Whether `typ` is an array without elements, or an array of such
/// arrays: Go's `Sizeof` answers 0 for it and does not look at what
/// an element is.
#[must_use]
pub fn is_empty_array(store: &Store, mut typ: TypeId) -> bool {
    let mut met = Vec::new();
    while let Some(Type::Array(array)) = made_of(store, typ)
        && !met.contains(&typ)
    {
        if array.len.get() <= 0 {
            return true;
        }
        met.push(typ);
        typ = array.elem;
    }
    false
}

/// Whether Go's `Alignof` of `typ` never ends, and so its `Sizeof`
/// unless the type [`is_empty_array`]: a value of the type holds a
/// value of a declared type that holds a value of itself.
///
/// Only a store with a type that the checker found to hold itself
/// after something had asked what is under it has such a type: the
/// type is invalid, and what is under it stays. [`Sizes`] must not be
/// asked about one.
#[must_use]
pub fn is_endless(store: &Store, typ: TypeId) -> bool {
    holds_itself(store, typ, &mut Vec::new())
}

/// [`is_endless`] for a type that the types of `path` hold.
fn holds_itself(store: &Store, typ: TypeId, path: &mut Vec<TypeId>) -> bool {
    if path.contains(&typ) {
        return true;
    }
    path.push(typ);
    let made_of = made_of(store, typ);
    let endless = if let Some(Type::Array(array)) = made_of {
        holds_itself(store, array.elem, path)
    } else if let Some(Type::Struct(strukt)) = made_of {
        let fields = strukt.fields.of(&store.types.pools().objs);
        let mut types = fields
            .iter()
            .filter_map(|&field| store.objects.get(field)?.typ);
        types.any(|typ| holds_itself(store, typ, path))
    } else {
        false
    };
    path.pop();
    endless
}

/// An architecture with the size of a word and the largest alignment.
type Arch = (&'static str, i64, i64);

/// What the gc compiler knows: Go's `gcArchSizes`.
const GC: [Arch; 16] = [
    ("386", 4, 4),
    ("amd64", 8, 8),
    ("amd64p32", 4, 8),
    ("arm", 4, 4),
    ("arm64", 8, 8),
    ("loong64", 8, 8),
    ("mips", 4, 4),
    ("mipsle", 4, 4),
    ("mips64", 8, 8),
    ("mips64le", 8, 8),
    ("ppc64", 8, 8),
    ("ppc64le", 8, 8),
    ("riscv64", 8, 8),
    ("s390x", 8, 8),
    ("sparc64", 8, 8),
    ("wasm", 8, 8),
];

/// What gccgo knows: Go's `gccgoArchSizes`.
const GCCGO: [Arch; 30] = [
    ("386", 4, 4),
    ("alpha", 8, 8),
    ("amd64", 8, 8),
    ("amd64p32", 4, 8),
    ("arm", 4, 8),
    ("armbe", 4, 8),
    ("arm64", 8, 8),
    ("arm64be", 8, 8),
    ("ia64", 8, 8),
    ("loong64", 8, 8),
    ("m68k", 4, 2),
    ("mips", 4, 8),
    ("mipsle", 4, 8),
    ("mips64", 8, 8),
    ("mips64le", 8, 8),
    ("mips64p32", 4, 8),
    ("mips64p32le", 4, 8),
    ("nios2", 4, 8),
    ("ppc", 4, 8),
    ("ppc64", 8, 8),
    ("ppc64le", 8, 8),
    ("riscv", 4, 8),
    ("riscv64", 8, 8),
    ("s390", 4, 8),
    ("s390x", 8, 8),
    ("sh", 4, 8),
    ("shbe", 4, 8),
    ("sparc", 4, 8),
    ("sparc64", 8, 8),
    ("wasm", 8, 8),
];

/// The paths of the packages whose empty struct `align64` is aligned to
/// eight bytes.
const ATOMIC: [&str; 2] = ["sync/atomic", "internal/runtime/atomic"];

/// How a compiler lays out the types of an architecture: Go's `Sizes`,
/// for the compilers and architectures that `SizesFor` knows.
///
/// An alignment is then always 1, 2, 4 or 8, which Go's own rounding
/// asserts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sizes {
    /// The size of a word in bytes.
    word: i64,
    /// The largest alignment in bytes.
    max_align: i64,
    /// Whether arrays and structs are laid out as the gc compiler does
    /// it, Go's `gcSizes`, and not as Go's `StdSizes` does it.
    gc: bool,
}

/// The alignment and the size of a type. None where Go panics.
#[derive(Clone, Copy)]
struct Room {
    align: Option<i64>,
    size: Option<i64>,
}

impl Room {
    /// What Go panics for.
    const NONE: Self = Self {
        align: None,
        size: None,
    };
}

/// The smallest multiple of `align` from `size` on, as Go's `align`.
/// It can pass the largest number and is negative then.
const fn round(size: i64, align: i64) -> i64 {
    size.wrapping_add(align - 1) & !(align - 1)
}

/// The offset of a field that starts no earlier than `from` and where
/// the next field starts no earlier, as one round of Go's `Offsetsof`.
/// Negative for a struct that is too large, and None where Go panics.
fn place(from: i64, field: Room) -> Option<(i64, i64)> {
    if from < 0 {
        return Some((-1, from));
    }
    let at = round(from, field.align?);
    let size = field.size?;
    let next = if size >= 0 && at >= 0 {
        at.wrapping_add(size)
    } else {
        -1
    };
    Some((at, next))
}

/// Whether `typ` is `align64` of `sync/atomic`, as Go's
/// `_IsSyncAtomicAlign64`.
fn is_align64(store: &Store, typ: TypeId) -> bool {
    let named = as_named(store, typ).and_then(|named| store.types.named(named));
    let object = named.and_then(|named| Some((named.obj, store.objects.get(named.obj)?)));
    object.is_some_and(|(obj, object)| {
        let pkg = object.pkg.map(|pkg| path(store, pkg));
        name(store, obj) == "align64" && pkg.is_some_and(|path| ATOMIC.contains(&path))
    })
}

impl Sizes {
    /// What Go uses when it is told nothing: the gc compiler on amd64.
    pub const DEFAULT: Self = Self {
        word: 8,
        max_align: 8,
        gc: true,
    };

    /// The sizes of a compiler for an architecture, as Go's `SizesFor`.
    /// None for a pair that Go does not know.
    #[must_use]
    pub fn of(compiler: &str, arch: &str) -> Option<Self> {
        let (known, gc): (&[Arch], bool) = match compiler {
            "gc" => (&GC, true),
            "gccgo" => (&GCCGO, false),
            _ => return None,
        };
        let &(_, word, max_align) = known.iter().find(|(name, ..)| *name == arch)?;
        Some(Self {
            word,
            max_align,
            gc,
        })
    }

    /// The alignment of a variable of type `typ`, as Go's `Alignof`.
    /// None where Go panics: a type parameter, a union, the type of an
    /// untyped constant that is no string.
    #[must_use]
    pub fn alignof(self, store: &Store, typ: TypeId) -> Option<i64> {
        self.room(store, typ).align
    }

    /// The size of a variable of type `typ`, as Go's `Sizeof`. Negative
    /// for a type that is too large, and None where Go panics: a type
    /// parameter, a union, the type of an untyped constant.
    #[must_use]
    pub fn sizeof(self, store: &Store, typ: TypeId) -> Option<i64> {
        self.room(store, typ).size
    }

    /// The offsets of struct fields that follow each other, as Go's
    /// `Offsetsof`. Negative for a field of a struct that is too large,
    /// and None where Go panics.
    #[must_use]
    pub fn offsetsof(self, store: &Store, fields: &[ObjId]) -> Option<Vec<i64>> {
        let mut offsets = Vec::with_capacity(fields.len());
        let mut from = 0;
        for &field in fields {
            let (at, next) = place(from, self.field(store, field))?;
            offsets.push(at);
            from = next;
        }
        Some(offsets)
    }

    /// What a word takes, and any type that is one: a pointer, a map, a
    /// channel, a function.
    fn one_word(self) -> Room {
        self.natural(self.word, false)
    }

    /// A type of `size` bytes that is aligned by its size, or by the
    /// half of it for a complex number, up to the largest alignment.
    fn natural(self, size: i64, complex: bool) -> Room {
        let align = if complex { size / 2 } else { size };
        Room {
            align: Some(align.min(self.max_align)),
            size: Some(size),
        }
    }

    /// A type of some words that is aligned as a word is: a string, a
    /// slice, an interface.
    const fn words(self, count: i64) -> Room {
        Room {
            align: Some(self.word),
            size: Some(self.word * count),
        }
    }

    fn field(self, store: &Store, field: ObjId) -> Room {
        let typ = store.objects.get(field).and_then(|field| field.typ);
        typ.map_or(Room::NONE, |typ| self.room(store, typ))
    }

    /// The room of a declared type that stands for no type: a word for
    /// one without an underlying type, and none where Go panics for an
    /// instance that it cannot expand.
    #[cold]
    fn unknown(self, broken: bool) -> Room {
        if broken { Room::NONE } else { self.one_word() }
    }

    fn room(self, store: &Store, typ: TypeId) -> Room {
        let node = store.types.get(typ);
        // Only a type that is declared needs a look for what it stands
        // for, and it is never the type of an untyped constant.
        let declared = matches!(node, Type::Named(_) | Type::Alias(_));
        let node = if declared {
            if is_type_param(store, typ) {
                return Room::NONE;
            }
            let (under, broken) = behind(store, typ);
            let Some(under) = under else {
                return self.unknown(broken);
            };
            store.types.get(under)
        } else {
            node
        };
        match node {
            Type::Basic(basic) => self.basic(basic, declared),
            Type::Array(array) => {
                let elem = self.room(store, array.elem);
                Room {
                    align: elem.align,
                    size: self.array(array.len, elem),
                }
            }
            Type::Slice(_) => self.words(3),
            Type::Interface(_) => self.words(2),
            Type::Struct(fields) => {
                let fields = fields.fields.of(&store.types.pools().objs);
                self.strukt(store, typ, fields)
            }
            Type::Union(_) | Type::TypeParam(_) => Room::NONE,
            Type::Pointer(_)
            | Type::Map(_)
            | Type::Chan(_)
            | Type::Tuple(_)
            | Type::Signature(_)
            | Type::Named(_)
            | Type::Alias(_) => self.one_word(),
        }
    }

    /// What a type takes whose underlying type is `basic`. A `declared`
    /// one is not the type of an untyped constant, whatever is under it.
    fn basic(self, basic: Basic, declared: bool) -> Room {
        let size = match basic {
            Basic::Bool | Basic::Int8 | Basic::Uint8 | Basic::Byte => 1,
            Basic::Int16 | Basic::Uint16 => 2,
            Basic::Int32 | Basic::Uint32 | Basic::Float32 | Basic::Rune => 4,
            Basic::Int64 | Basic::Uint64 | Basic::Float64 | Basic::Complex64 => 8,
            Basic::Complex128 => 16,
            Basic::String => self.word * 2,
            Basic::Invalid
            | Basic::Int
            | Basic::Uint
            | Basic::Uintptr
            | Basic::UnsafePointer
            | Basic::UntypedBool
            | Basic::UntypedInt
            | Basic::UntypedRune
            | Basic::UntypedFloat
            | Basic::UntypedComplex
            | Basic::UntypedString
            | Basic::UntypedNil => self.word,
        };
        let info = basic.info();
        let sized = self.natural(size, info.any(Info::COMPLEX));
        // Go asserts that it is not asked for the size of the type of an
        // untyped constant, and does not need the size to align a
        // string.
        let typed = declared || !info.any(Info::UNTYPED);
        let string = info.any(Info::STRING);
        Room {
            align: if string {
                Some(self.word)
            } else {
                sized.align.filter(|_| typed)
            },
            size: sized.size.filter(|_| typed),
        }
    }

    /// The size of an array of `len` elements.
    fn array(self, len: Len, elem: Room) -> Option<i64> {
        let count = len.get();
        if count <= 0 {
            return Some(0);
        }
        let size = elem.size?;
        if size <= 0 {
            return Some(size.signum());
        }
        if self.gc {
            return Some(size.checked_mul(count).unwrap_or(-1));
        }
        // An element starts where the one before it ends, rounded up,
        // and the last one is not rounded.
        let step = round(size, elem.align?);
        let before = step.checked_mul(count - 1).filter(|_| step > 0);
        Some(before.map_or(-1, |before| before.wrapping_add(size)))
    }

    /// What the struct `typ` of these fields takes.
    fn strukt(self, store: &Store, typ: TypeId, fields: &[ObjId]) -> Room {
        let lone = fields.is_empty() && is_align64(store, typ);
        let mut align = Some(if lone { 8 } else { 1 });
        let mut walk = Some((0, 0));
        let mut last = Some(0);
        for &field in fields {
            let room = self.field(store, field);
            align = align.zip(room.align).map(|(most, own)| most.max(own));
            walk = walk.and_then(|(_, from)| place(from, room));
            last = room.size;
        }
        let size = walk.zip(last).and_then(|((at, _), last)| {
            if at < 0 || last < 0 {
                return Some(-1);
            }
            if !self.gc {
                return Some(at.wrapping_add(last));
            }
            // The last field of a struct takes a byte at least when it
            // is not the first thing in it, and the size is rounded up
            // to the alignment. Go asserts that the end is in range.
            let last = if at > 0 && last == 0 { 1 } else { last };
            let end = at.wrapping_add(last);
            (end >= 0).then_some(round(end, align?))
        });
        Room { align, size }
    }
}
