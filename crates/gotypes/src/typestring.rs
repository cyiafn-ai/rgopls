//! The text of a type: Go's `TypeString`, `WriteType` and
//! `WriteSignature`.
//!
//! Go's writer calls itself for each type inside a type. This one keeps
//! the work that is left on a stack of its own, because a type can be
//! nested as deep as a source file allows, which is deeper than a thread's
//! stack.

use std::borrow::Cow;

use gosyntax::literal::quote;

use crate::basic::Basic;
use crate::declare::path;
use crate::id::{List, ObjId, PkgId, TypeId};
use crate::names::Name;
use crate::nesting::Nesting;
use crate::store::Store;
use crate::types::{Signature, Struct, Type};
use crate::typesteps::{Step, kind_name, signature_steps, type_params_steps, type_steps};

/// How the package of a type name is written, as Go's `Qualifier`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qualifier {
    /// By its import path: Go's nil qualifier.
    Path,
    /// By its import path, and not at all for this package: Go's
    /// `RelativeTo`.
    RelativeTo(PkgId),
    /// As the checker of this package writes it in its errors: not at
    /// all for the package itself, by its name for another, and by its
    /// quoted import path where two packages have that name among
    /// this package and what it imports, directly or not.
    Name(PkgId),
    /// Not at all for this package and by its name for another: what
    /// x/tools' `FileQualifier` writes for a file that gives no
    /// import a name of its own. See [`Spelling::file`].
    Called(PkgId),
    /// Not at all: Go's qualifier that answers the empty string.
    Bare,
}

/// How packages are written: by a qualifier and, before it, by the
/// names a file gives its imports.
#[derive(Clone, Copy, Debug)]
pub struct Spelling<'a> {
    /// How a package is written that the file gives no name.
    qualifier: Qualifier,
    /// The names a file gives to imports, each after the import path,
    /// which go before the qualifier for any package but its own.
    renamed: &'a [(String, String)],
}

impl From<Qualifier> for Spelling<'_> {
    fn from(qualifier: Qualifier) -> Self {
        Self {
            qualifier,
            renamed: &[],
        }
    }
}

impl<'a> Spelling<'a> {
    /// As a file of the package `this` would write it: x/tools'
    /// `FileQualifier`. `renamed` are the imports of the file that
    /// have a name other than `_`: the import path and the name, in
    /// the order of the file.
    #[must_use]
    pub const fn file(this: PkgId, renamed: &'a [(String, String)]) -> Self {
        Self {
            qualifier: Qualifier::Called(this),
            renamed,
        }
    }

    /// What is written before a name of the package `pkg` and a dot,
    /// and nothing where no package is written.
    #[must_use]
    pub fn prefix(self, store: &'a Store, pkg: PkgId) -> Cow<'a, str> {
        let renamed = |&(path, _): &&(String, String)| path == self::path(store, pkg);
        let own = self.qualifier == Qualifier::Called(pkg);
        // The last import of a path names it, and a dot leaves the
        // names bare.
        match self.renamed.iter().rfind(renamed).filter(|_| !own) {
            Some((_, name)) if name == "." => Cow::Borrowed(""),
            Some((_, name)) => Cow::Borrowed(name),
            None => self.qualifier.prefix(store, pkg),
        }
    }
}

impl Qualifier {
    /// What is written before a name of the package `pkg` and a dot,
    /// and nothing where no package is written.
    #[must_use]
    pub fn prefix(self, store: &Store, pkg: PkgId) -> Cow<'_, str> {
        Cow::Borrowed(match self {
            Self::RelativeTo(this) | Self::Name(this) | Self::Called(this) if this == pkg => "",
            Self::Bare => "",
            Self::RelativeTo(_) | Self::Path => path(store, pkg),
            Self::Name(this) => {
                let name = store.packages.get(pkg).map_or(Name::EMPTY, |pkg| pkg.name);
                if shared(store, this, name) {
                    return Cow::Owned(quote(path(store, pkg)));
                }
                store.names.get(name)
            }
            Self::Called(_) => {
                let name = store.packages.get(pkg).map_or(Name::EMPTY, |pkg| pkg.name);
                store.names.get(name)
            }
        })
    }
}

/// Whether two packages of different import paths are named `name`
/// among `this` and the packages it imports, directly or not: what
/// Go's `Checker.qualifier` reads from its `pkgPathMap`.
fn shared(store: &Store, this: PkgId, name: Name) -> bool {
    let mut seen = vec![false; store.packages.len()];
    let (mut todo, mut first) = (vec![this], None);
    while let Some(id) = todo.pop() {
        let Some(package) = store.packages.get(id) else {
            continue;
        };
        if seen.get(id.index()).copied().unwrap_or(true) {
            continue;
        }
        if let Some(seen) = seen.get_mut(id.index()) {
            *seen = true;
        }
        if package.name == name && *first.get_or_insert(package.path) != package.path {
            return true;
        }
        todo.extend_from_slice(&package.imports);
    }
    false
}

/// The steps the work has room for when a type is entered, so that the
/// work of most types is allocated once.
const STEPS: usize = 24;

/// Go's `typeWriter`.
struct Writer<'a> {
    /// Where the types are.
    store: &'a Store,
    /// Where the text goes.
    out: &'a mut String,
    /// How packages are written.
    spelling: Spelling<'a>,
    /// The types that are being written.
    path: Nesting,
    /// The work that is left, last piece first.
    todo: Vec<Step>,
    /// Whether the names of parameters are written: Go's `paramNames`.
    names: bool,
    /// Which field has its package written after it.
    mark: Mark,
}

/// Go's `pkgInfo`: whether a field is followed by its package.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// No field is.
    None,
    /// The next field that is not exported is, and none after it.
    Next,
    /// The field to be marked has no package, where Go panics.
    Lost,
}

/// The bytes a text starts with room for, which most types fit in.
pub const ROOM: usize = 64;

/// The text of `typ`, as Go's `TypeString`.
#[must_use]
pub fn type_string<'a, S: Into<Spelling<'a>>>(
    store: &'a Store,
    typ: Option<TypeId>,
    spelling: S,
) -> String {
    let mut out = String::with_capacity(ROOM);
    write_type(store, &mut out, typ, spelling);
    out
}

/// Appends the text of `typ` to `out`, as Go's `WriteType`.
pub fn write_type<'a, S: Into<Spelling<'a>>>(
    store: &'a Store,
    out: &mut String,
    typ: Option<TypeId>,
    spelling: S,
) {
    Writer::new(store, out, spelling.into()).run(|writer| writer.step(Step::Type(typ)));
}

/// Appends the text of the function type `signature` to `out` without
/// `func`, as Go's `WriteSignature`.
pub fn write_signature<'a, S: Into<Spelling<'a>>>(
    store: &'a Store,
    out: &mut String,
    signature: Signature,
    spelling: S,
) {
    Writer::new(store, out, spelling.into()).run(|writer| {
        signature_steps(store, signature, &mut writer.todo);
    });
}

/// Appends the text of the function type `signature` to `out` as Go's
/// error messages have it: without `func` and without the names of
/// parameters. Without a `qualifier` the paths are full and the first
/// field that is not exported is followed by its package, so that two
/// types of one text can be told apart. The answer is false where Go
/// panics: that field has no package.
pub fn write_bare_signature(
    store: &Store,
    out: &mut String,
    signature: Signature,
    qualifier: Option<Qualifier>,
) -> bool {
    let mut writer = Writer::new(store, out, qualifier.unwrap_or(Qualifier::Path).into());
    writer.names = false;
    if qualifier.is_none() {
        writer.mark = Mark::Next;
    }
    writer.run(|writer| signature_steps(store, signature, &mut writer.todo))
}

/// Appends the text of a list of type parameters to `out`, in brackets.
pub fn write_type_params<'a, S: Into<Spelling<'a>>>(
    store: &'a Store,
    out: &mut String,
    tparams: List<TypeId>,
    spelling: S,
) {
    Writer::new(store, out, spelling.into()).run(|writer| {
        type_params_steps(store, tparams, &mut writer.todo);
    });
}

impl<'a> Writer<'a> {
    /// A writer of Go's default text.
    fn new(store: &'a Store, out: &'a mut String, spelling: Spelling<'a>) -> Self {
        Self {
            store,
            out,
            spelling,
            path: Nesting::default(),
            todo: Vec::new(),
            names: true,
            mark: Mark::None,
        }
    }

    /// Writes what `first` writes and plans. The answer is false where
    /// Go panics.
    fn run(mut self, first: impl FnOnce(&mut Self)) -> bool {
        first(&mut self);
        self.todo.reverse();
        while let Some(step) = self.todo.pop() {
            let mark = self.todo.len();
            self.step(step);
            if let Some(planned) = self.todo.get_mut(mark..) {
                planned.reverse();
            }
        }
        self.mark != Mark::Lost
    }

    /// Does one piece of work. What it plans, it appends to the work in
    /// the order it is to be written.
    fn step(&mut self, step: Step) {
        match step {
            Step::Type(None) => self.out.push_str("<nil>"),
            Step::Type(Some(typ)) => self.enter(typ),
            Step::Leave => self.path.pop(),
            Step::Text(text) => self.out.push_str(text),
            Step::Name(name) => self.out.push_str(self.store.names.get(name)),
            Step::Tag(name) => {
                self.out.push(' ');
                self.out.push_str(&quote(self.store.names.get(name)));
            }
            Step::Int(number) => self.out.push_str(&number.to_string()),
            Step::TypeName(obj) => self.type_name(obj),
            Step::Fields(strukt, at) => self.fields(strukt, at),
            Step::Param(name) => {
                if self.names {
                    self.out.push_str(self.store.names.get(name));
                    self.out.push(' ');
                }
            }
            Step::Package(pkg) => self.package(pkg),
        }
    }

    /// Writes the package of a field as a comment. Go panics for a
    /// field without a package.
    #[inline(never)]
    fn package(&mut self, pkg: Option<PkgId>) {
        let Some(pkg) = pkg else {
            self.mark = Mark::Lost;
            return;
        };
        self.out.push_str(" /* package ");
        self.out.push_str(path(self.store, pkg));
        self.out.push_str(" */ ");
    }

    /// Writes `typ`, or that it is inside itself.
    fn enter(&mut self, typ: TypeId) {
        let node = self.store.types.get(typ);
        if let Type::Basic(basic) = node {
            // Nothing is inside a basic type: it is written at once, and
            // the text of one needs no memory but its own.
            if basic == Basic::UnsafePointer {
                self.type_name(self.store.universe.pointer);
            } else {
                self.out.push_str(basic.name());
            }
            return;
        }
        if self.path.has(typ) {
            self.out.push_str("<cycle to *");
            self.out.push_str(kind_name(node));
            self.out.push('>');
            return;
        }
        self.path.push(typ);
        self.todo.reserve(STEPS);
        type_steps(self.store, typ, node, &mut self.todo);
        self.todo.push(Step::Leave);
    }

    /// Writes the name of the type that `obj` declares, with its package.
    fn type_name(&mut self, obj: ObjId) {
        let Some(object) = self.store.objects.get(obj) else {
            return;
        };
        let prefix = object.pkg.map_or(Cow::Borrowed(""), |pkg| {
            self.spelling.prefix(self.store, pkg)
        });
        if !prefix.is_empty() {
            self.out.push_str(&prefix);
            self.out.push('.');
        }
        self.out.push_str(self.store.names.get(object.name));
    }

    /// Writes the field `at` of `strukt` and plans the rest, or writes
    /// the closing brace.
    fn fields(&mut self, strukt: Struct, at: usize) {
        let pools = self.store.types.pools();
        let field = strukt.fields.of(&pools.objs).get(at);
        let Some(object) = field.and_then(|&field| self.store.objects.get(field)) else {
            self.out.push('}');
            return;
        };
        if at > 0 {
            self.out.push_str("; ");
        }
        if !object.is_embedded() {
            self.out.push_str(self.store.names.get(object.name));
            self.out.push(' ');
        }
        self.todo.push(Step::Type(object.typ));
        if self.mark == Mark::Next && !self.store.names.is_exported(object.name) {
            // Only the first such field is marked, and none inside it.
            self.mark = Mark::None;
            self.todo.push(Step::Package(object.pkg));
        }
        let tag = strukt.tags().of(&pools.tags).get(at).copied();
        if let Some(tag) = tag.filter(|&tag| tag != Name::EMPTY) {
            self.todo.push(Step::Tag(tag));
        }
        self.todo.push(Step::Fields(strukt, at + 1));
    }
}
