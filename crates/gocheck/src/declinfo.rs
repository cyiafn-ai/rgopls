//! The declarations of the package scope: Go's `declInfo`, what a
//! declaration declares, and the groups of variables that share one
//! value.

use std::num::NonZeroU32;

use gosyntax::ast::{ExprId, FuncDecl, Id, TypeSpec};
use gotypes::ObjId;

/// What a declaration declares, with what only that kind has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declares {
    /// A constant.
    Const {
        /// Whether it inherits its type and its value from the
        /// constant above it.
        inherited: bool,
        /// The place of its spec in its declaration: what `iota` is
        /// in its value.
        iota: u32,
    },
    /// A variable, and the group it is in if it shares one value with
    /// the other variables of its spec: the place of the group among
    /// the groups, counted from one.
    Var(Option<NonZeroU32>),
    /// A type as written.
    Type {
        /// The spec that declares it, in the file of the declaration.
        spec: Id<TypeSpec>,
        /// Whether it has a `=` and so declares an alias.
        alias: bool,
    },
    /// A function or a method, as written.
    Func(Id<FuncDecl>),
}

/// The variables of a spec that has one value for several names: what
/// the declarations of the names share in Go's one `declInfo`.
#[derive(Debug)]
pub struct Group {
    /// The variables, also those that the package scope did not take.
    pub lhs: Vec<ObjId>,
    /// The declaration that keeps what the value refers to: the first
    /// of the group. None of them when the scope took no variable.
    pub owner: Option<usize>,
    /// Whether the order of the values has the value of the group.
    pub emitted: bool,
}

/// The declaration of an object of the package scope: Go's `declInfo`.
#[derive(Debug)]
pub struct Decl {
    /// The object.
    pub obj: ObjId,
    /// The file that declares it.
    pub file: usize,
    /// The type as written, if any.
    pub typ: Option<ExprId>,
    /// The value as written. A constant may inherit it.
    pub init: Option<ExprId>,
    /// What it declares.
    pub what: Declares,
    /// Whether the check of the object began. While it has no type
    /// yet, it is on Go's path of the objects that are being checked.
    pub on_path: bool,
    /// The declarations that the value refers to, each as its number.
    /// One may be listed more than once. The variables of a group
    /// keep them in the declaration of the first.
    pub deps: Vec<u32>,
}

impl Decl {
    /// Whether the declaration is of a constant.
    pub const fn is_const(&self) -> bool {
        matches!(self.what, Declares::Const { .. })
    }

    /// Whether the declaration is of a type.
    pub const fn is_type(&self) -> bool {
        matches!(self.what, Declares::Type { .. })
    }

    /// Whether the declaration is of a function or a method.
    pub const fn is_func(&self) -> bool {
        matches!(self.what, Declares::Func(_))
    }
}
