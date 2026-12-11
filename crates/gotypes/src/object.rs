//! What a name is declared as: Go's `Object` and its eight kinds.

use goconstant::Value;
use gosyntax::ast::Pos;

use crate::basic::Basic;
use crate::id::{ConstRef, ObjId, PkgId, ScopeId, TypeId};
use crate::names::Name;

/// What kind of variable a variable is, as Go's `VarKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarKind {
    /// A variable of a package.
    Package,
    /// A local variable.
    Local,
    /// The receiver of a method.
    Recv,
    /// A parameter of a function.
    Param,
    /// A result of a function.
    Result,
    /// A field of a struct.
    Field,
}

/// A function that is predeclared or of package `unsafe`, in Go's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    /// `append`.
    Append,
    /// `cap`.
    Cap,
    /// `clear`.
    Clear,
    /// `close`.
    Close,
    /// `complex`.
    Complex,
    /// `copy`.
    Copy,
    /// `delete`.
    Delete,
    /// `imag`.
    Imag,
    /// `len`.
    Len,
    /// `make`.
    Make,
    /// `max`.
    Max,
    /// `min`.
    Min,
    /// `new`.
    New,
    /// `panic`.
    Panic,
    /// `print`.
    Print,
    /// `println`.
    Println,
    /// `real`.
    Real,
    /// `recover`.
    Recover,
    /// `unsafe.Add`.
    Add,
    /// `unsafe.Alignof`.
    Alignof,
    /// `unsafe.Offsetof`.
    Offsetof,
    /// `unsafe.Sizeof`.
    Sizeof,
    /// `unsafe.Slice`.
    Slice,
    /// `unsafe.SliceData`.
    SliceData,
    /// `unsafe.String`.
    String,
    /// `unsafe.StringData`.
    StringData,
}

impl Builtin {
    /// Every function, in Go's order.
    pub const ALL: [Self; 26] = [
        Self::Append,
        Self::Cap,
        Self::Clear,
        Self::Close,
        Self::Complex,
        Self::Copy,
        Self::Delete,
        Self::Imag,
        Self::Len,
        Self::Make,
        Self::Max,
        Self::Min,
        Self::New,
        Self::Panic,
        Self::Print,
        Self::Println,
        Self::Real,
        Self::Recover,
        Self::Add,
        Self::Alignof,
        Self::Offsetof,
        Self::Sizeof,
        Self::Slice,
        Self::SliceData,
        Self::String,
        Self::StringData,
    ];

    /// How many arguments the function takes at least, and whether it
    /// takes more: `nargs` and `variadic` of Go's `predeclaredFuncs`.
    #[must_use]
    pub const fn arity(self) -> (usize, bool) {
        match self {
            Self::Recover => (0, false),
            Self::Print | Self::Println => (0, true),
            Self::Append | Self::Make | Self::Max | Self::Min => (1, true),
            Self::Complex | Self::Copy | Self::Delete | Self::Add | Self::Slice | Self::String => {
                (2, false)
            }
            Self::Cap
            | Self::Clear
            | Self::Close
            | Self::Imag
            | Self::Len
            | Self::New
            | Self::Panic
            | Self::Real
            | Self::Alignof
            | Self::Offsetof
            | Self::Sizeof
            | Self::SliceData
            | Self::StringData => (1, false),
        }
    }

    /// Whether a call of the function may stand as a statement: the
    /// `kind` of Go's `predeclaredFuncs`.
    #[must_use]
    pub const fn is_statement(self) -> bool {
        matches!(
            self,
            Self::Clear
                | Self::Close
                | Self::Copy
                | Self::Delete
                | Self::Panic
                | Self::Print
                | Self::Println
                | Self::Recover
        )
    }

    /// The name of the function.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Append => "append",
            Self::Cap => "cap",
            Self::Clear => "clear",
            Self::Close => "close",
            Self::Complex => "complex",
            Self::Copy => "copy",
            Self::Delete => "delete",
            Self::Imag => "imag",
            Self::Len => "len",
            Self::Make => "make",
            Self::Max => "max",
            Self::Min => "min",
            Self::New => "new",
            Self::Panic => "panic",
            Self::Print => "print",
            Self::Println => "println",
            Self::Real => "real",
            Self::Recover => "recover",
            Self::Add => "Add",
            Self::Alignof => "Alignof",
            Self::Offsetof => "Offsetof",
            Self::Sizeof => "Sizeof",
            Self::Slice => "Slice",
            Self::SliceData => "SliceData",
            Self::String => "String",
            Self::StringData => "StringData",
        }
    }
}

/// The kind of an object, with what only that kind has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjKind {
    /// The name of an imported package.
    PkgName {
        /// The package the name stands for.
        imported: PkgId,
    },
    /// A constant, by its value.
    Const(ConstRef),
    /// The name of a type.
    TypeName,
    /// A variable, a parameter, a result or a field.
    Var {
        /// Which of them.
        kind: VarKind,
        /// Whether it is an embedded field, named by its type.
        embedded: bool,
        /// The variable it was instantiated from.
        origin: Option<ObjId>,
    },
    /// A function or a method.
    Func {
        /// Whether the receiver is a pointer, for a method that has no
        /// type yet.
        has_ptr_recv: bool,
        /// The function it was instantiated from.
        origin: Option<ObjId>,
    },
    /// A label.
    Label {
        /// Whether a statement uses the label.
        used: bool,
    },
    /// A built-in function.
    Builtin(Builtin),
    /// `nil`.
    Nil,
}

/// An object. Every kind has these, as Go's `object` struct.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Object {
    /// The name.
    pub name: Name,
    /// The type.
    pub typ: Option<TypeId>,
    /// The package it belongs to: none for a label and for an object of
    /// the universe.
    pub pkg: Option<PkgId>,
    /// The scope it is declared in: none for a method and a field.
    pub parent: Option<ScopeId>,
    /// Where its identifier is declared.
    pub pos: Pos,
    /// From where in its scope it can be seen.
    pub scope_pos: Pos,
    /// Its place among the objects of its package, from 1.
    pub order: u32,
    /// The kind.
    pub kind: ObjKind,
}

impl Object {
    /// An object that no scope holds yet.
    #[must_use]
    pub const fn new(kind: ObjKind, pos: Pos, pkg: Option<PkgId>, name: Name) -> Self {
        Self {
            name,
            typ: None,
            pkg,
            parent: None,
            pos,
            scope_pos: Pos::NONE,
            order: 0,
            kind,
        }
    }

    /// The object with the type `typ`.
    #[must_use]
    pub const fn of(mut self, typ: Option<TypeId>) -> Self {
        self.typ = typ;
        self
    }

    /// A variable of the kind `kind`.
    #[must_use]
    pub const fn var(kind: VarKind, pos: Pos, pkg: Option<PkgId>, name: Name) -> Self {
        let kind = ObjKind::Var {
            kind,
            embedded: false,
            origin: None,
        };
        Self::new(kind, pos, pkg, name)
    }

    /// A field of a struct, as Go's `NewField`.
    #[must_use]
    pub const fn field(pos: Pos, pkg: Option<PkgId>, name: Name, embedded: bool) -> Self {
        let kind = ObjKind::Var {
            kind: VarKind::Field,
            embedded,
            origin: None,
        };
        Self::new(kind, pos, pkg, name)
    }

    /// A function or a method, as Go's `NewFunc`.
    #[must_use]
    pub const fn func(pos: Pos, pkg: Option<PkgId>, name: Name) -> Self {
        let kind = ObjKind::Func {
            has_ptr_recv: false,
            origin: None,
        };
        Self::new(kind, pos, pkg, name)
    }

    /// The name of a type, as Go's `NewTypeName`.
    #[must_use]
    pub const fn type_name(pos: Pos, pkg: Option<PkgId>, name: Name) -> Self {
        Self::new(ObjKind::TypeName, pos, pkg, name)
    }

    /// The name of the imported package `imported`, as Go's `NewPkgName`.
    #[must_use]
    pub const fn pkg_name(pos: Pos, pkg: Option<PkgId>, name: Name, imported: PkgId) -> Self {
        Self::new(ObjKind::PkgName { imported }, pos, pkg, name).of(Some(Basic::Invalid.id()))
    }

    /// A label, as Go's `NewLabel`.
    #[must_use]
    pub const fn label(pos: Pos, pkg: Option<PkgId>, name: Name) -> Self {
        Self::new(ObjKind::Label { used: false }, pos, pkg, name).of(Some(Basic::Invalid.id()))
    }

    /// Whether the object is a field of a struct.
    #[must_use]
    pub const fn is_field(&self) -> bool {
        matches!(
            self.kind,
            ObjKind::Var {
                kind: VarKind::Field,
                ..
            }
        )
    }

    /// Whether the object is an embedded field.
    #[must_use]
    pub const fn is_embedded(&self) -> bool {
        matches!(self.kind, ObjKind::Var { embedded: true, .. })
    }
}

/// The objects of a store.
#[derive(Debug, Default)]
pub struct Objects {
    /// Every object.
    list: Vec<Object>,
    /// The values of the constants.
    values: Vec<Value>,
}

impl Objects {
    /// How many objects there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.list.len()
    }

    /// Whether there is no object.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The object `id` names, if it is of this store.
    #[must_use]
    pub fn get(&self, id: ObjId) -> Option<&Object> {
        self.list.get(id.index())
    }

    /// The object `id` names, to change it.
    pub fn get_mut(&mut self, id: ObjId) -> Option<&mut Object> {
        self.list.get_mut(id.index())
    }

    /// Whether the arena can hold no further object. Nothing may read
    /// what was made from a full arena.
    #[must_use]
    pub fn is_full(&self) -> bool {
        ObjId::at(self.list.len()).is_none()
    }

    /// Adds an object. When the arena is full, nothing is added and the
    /// answer is the first object.
    pub fn push(&mut self, object: Object) -> ObjId {
        ObjId::at(self.list.len()).map_or(ObjId::FIRST, |id| {
            self.list.push(object);
            id
        })
    }

    /// Adds the constant `object` of the value `value`, as Go's
    /// `NewConst`.
    pub fn push_const(&mut self, object: Object, value: Value) -> ObjId {
        let Some(at) = ConstRef::at(self.values.len()).filter(|_| !self.is_full()) else {
            return ObjId::FIRST;
        };
        self.values.push(value);
        self.push(Object {
            kind: ObjKind::Const(at),
            ..object
        })
    }

    /// Gives the constant `id` the value `value`: the checker knows the
    /// value only once it has checked the declaration.
    pub fn set_value(&mut self, id: ObjId, value: Value) {
        let Some(ObjKind::Const(at)) = self.get(id).map(|object| object.kind) else {
            return;
        };
        if let Some(place) = self.values.get_mut(at.index()) {
            *place = value;
        }
    }

    /// The value of the constant `id`, as Go's `Const.Val`.
    #[must_use]
    pub fn value(&self, id: ObjId) -> Option<&Value> {
        let ObjKind::Const(at) = self.get(id)?.kind else {
            return None;
        };
        self.values.get(at.index())
    }
}
