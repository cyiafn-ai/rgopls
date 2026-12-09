//! The predeclared types: Go's `Basic`, `BasicKind` and `BasicInfo`.

use crate::id::TypeId;

/// What a basic type is: flags, as Go's `BasicInfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info(u8);

impl Info {
    /// A boolean type.
    pub const BOOLEAN: Self = Self(1);
    /// An integer type.
    pub const INTEGER: Self = Self(1 << 1);
    /// An unsigned integer type. Go sets it with [`Info::INTEGER`].
    pub const UNSIGNED: Self = Self(1 << 2);
    /// A floating-point type.
    pub const FLOAT: Self = Self(1 << 3);
    /// A complex type.
    pub const COMPLEX: Self = Self(1 << 4);
    /// A string type.
    pub const STRING: Self = Self(1 << 5);
    /// The type of an untyped constant or of `nil`.
    pub const UNTYPED: Self = Self(1 << 6);
    /// The types with an order.
    pub const ORDERED: Self = Self(Self::INTEGER.0 | Self::FLOAT.0 | Self::STRING.0);
    /// The numeric types.
    pub const NUMERIC: Self = Self(Self::INTEGER.0 | Self::FLOAT.0 | Self::COMPLEX.0);
    /// The types a constant can have.
    pub const CONST_TYPE: Self = Self(Self::BOOLEAN.0 | Self::NUMERIC.0 | Self::STRING.0);

    /// Whether any flag of `flags` is set.
    #[must_use]
    pub const fn any(self, flags: Self) -> bool {
        self.0 & flags.0 != 0
    }

    /// The flags of both: a type with any of them is of one kind or of
    /// the other.
    #[must_use]
    pub const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// The flags as Go numbers them.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }
}

/// A predeclared type. The order is Go's `BasicKind`, then the two types
/// that are another under a second name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Basic {
    /// The type of what has no valid type.
    Invalid,
    /// `bool`.
    Bool,
    /// `int`.
    Int,
    /// `int8`.
    Int8,
    /// `int16`.
    Int16,
    /// `int32`.
    Int32,
    /// `int64`.
    Int64,
    /// `uint`.
    Uint,
    /// `uint8`.
    Uint8,
    /// `uint16`.
    Uint16,
    /// `uint32`.
    Uint32,
    /// `uint64`.
    Uint64,
    /// `uintptr`.
    Uintptr,
    /// `float32`.
    Float32,
    /// `float64`.
    Float64,
    /// `complex64`.
    Complex64,
    /// `complex128`.
    Complex128,
    /// `string`.
    String,
    /// `unsafe.Pointer`.
    UnsafePointer,
    /// `untyped bool`.
    UntypedBool,
    /// `untyped int`.
    UntypedInt,
    /// `untyped rune`.
    UntypedRune,
    /// `untyped float`.
    UntypedFloat,
    /// `untyped complex`.
    UntypedComplex,
    /// `untyped string`.
    UntypedString,
    /// `untyped nil`.
    UntypedNil,
    /// `byte`: `uint8` under its other name.
    Byte,
    /// `rune`: `int32` under its other name.
    Rune,
}

/// The flags of the kinds, without and with [`Info::UNTYPED`].
const fn flags(of: u8, untyped: bool) -> Info {
    Info(if untyped { of | Info::UNTYPED.0 } else { of })
}

/// The row of a basic type in the tables.
struct Row {
    /// The place in [`Basic::ALL`].
    place: u32,
    /// The flags.
    info: Info,
    /// The name Go prints.
    name: &'static str,
}

impl Basic {
    /// Every basic type, in the order a store holds them.
    pub const ALL: [Self; 28] = [
        Self::Invalid,
        Self::Bool,
        Self::Int,
        Self::Int8,
        Self::Int16,
        Self::Int32,
        Self::Int64,
        Self::Uint,
        Self::Uint8,
        Self::Uint16,
        Self::Uint32,
        Self::Uint64,
        Self::Uintptr,
        Self::Float32,
        Self::Float64,
        Self::Complex64,
        Self::Complex128,
        Self::String,
        Self::UnsafePointer,
        Self::UntypedBool,
        Self::UntypedInt,
        Self::UntypedRune,
        Self::UntypedFloat,
        Self::UntypedComplex,
        Self::UntypedString,
        Self::UntypedNil,
        Self::Byte,
        Self::Rune,
    ];

    /// The row of the type.
    const fn row(self) -> Row {
        const UNSIGNED: u8 = Info::INTEGER.0 | Info::UNSIGNED.0;
        let (place, info, name) = match self {
            Self::Invalid => (0, flags(0, false), "invalid type"),
            Self::Bool => (1, flags(Info::BOOLEAN.0, false), "bool"),
            Self::Int => (2, flags(Info::INTEGER.0, false), "int"),
            Self::Int8 => (3, flags(Info::INTEGER.0, false), "int8"),
            Self::Int16 => (4, flags(Info::INTEGER.0, false), "int16"),
            Self::Int32 => (5, flags(Info::INTEGER.0, false), "int32"),
            Self::Int64 => (6, flags(Info::INTEGER.0, false), "int64"),
            Self::Uint => (7, flags(UNSIGNED, false), "uint"),
            Self::Uint8 => (8, flags(UNSIGNED, false), "uint8"),
            Self::Uint16 => (9, flags(UNSIGNED, false), "uint16"),
            Self::Uint32 => (10, flags(UNSIGNED, false), "uint32"),
            Self::Uint64 => (11, flags(UNSIGNED, false), "uint64"),
            Self::Uintptr => (12, flags(UNSIGNED, false), "uintptr"),
            Self::Float32 => (13, flags(Info::FLOAT.0, false), "float32"),
            Self::Float64 => (14, flags(Info::FLOAT.0, false), "float64"),
            Self::Complex64 => (15, flags(Info::COMPLEX.0, false), "complex64"),
            Self::Complex128 => (16, flags(Info::COMPLEX.0, false), "complex128"),
            Self::String => (17, flags(Info::STRING.0, false), "string"),
            Self::UnsafePointer => (18, flags(0, false), "Pointer"),
            Self::UntypedBool => (19, flags(Info::BOOLEAN.0, true), "untyped bool"),
            Self::UntypedInt => (20, flags(Info::INTEGER.0, true), "untyped int"),
            Self::UntypedRune => (21, flags(Info::INTEGER.0, true), "untyped rune"),
            Self::UntypedFloat => (22, flags(Info::FLOAT.0, true), "untyped float"),
            Self::UntypedComplex => (23, flags(Info::COMPLEX.0, true), "untyped complex"),
            Self::UntypedString => (24, flags(Info::STRING.0, true), "untyped string"),
            Self::UntypedNil => (25, flags(0, true), "untyped nil"),
            Self::Byte => (26, flags(UNSIGNED, false), "byte"),
            Self::Rune => (27, flags(Info::INTEGER.0, false), "rune"),
        };
        Row { place, info, name }
    }

    /// The flags of the type.
    #[must_use]
    pub const fn info(self) -> Info {
        self.row().info
    }

    /// The name of the type, as Go's `Basic.Name`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.row().name
    }

    /// The kind, as Go's `Basic.Kind`: `byte` is of the kind of `uint8`
    /// and `rune` of the kind of `int32`.
    #[must_use]
    pub const fn kind(self) -> Self {
        match self {
            Self::Byte => Self::Uint8,
            Self::Rune => Self::Int32,
            Self::Invalid
            | Self::Bool
            | Self::Int
            | Self::Int8
            | Self::Int16
            | Self::Int32
            | Self::Int64
            | Self::Uint
            | Self::Uint8
            | Self::Uint16
            | Self::Uint32
            | Self::Uint64
            | Self::Uintptr
            | Self::Float32
            | Self::Float64
            | Self::Complex64
            | Self::Complex128
            | Self::String
            | Self::UnsafePointer
            | Self::UntypedBool
            | Self::UntypedInt
            | Self::UntypedRune
            | Self::UntypedFloat
            | Self::UntypedComplex
            | Self::UntypedString
            | Self::UntypedNil => self,
        }
    }

    /// The number of the kind, as Go's `BasicKind`.
    #[must_use]
    pub const fn kind_number(self) -> u32 {
        self.kind().row().place
    }

    /// The type in every store: the basic types are the first types of a
    /// store, in the order of [`Basic::ALL`].
    #[must_use]
    pub const fn id(self) -> TypeId {
        TypeId::fixed(self.row().place)
    }
}
