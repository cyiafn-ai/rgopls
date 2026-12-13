//! Where the files that stand for Go's built-ins declare a name.
//!
//! This is `builtinDecl` of gopls's `internal/golang/definition.go`,
//! which reads `builtin.go` and `unsafe.go` with the object resolution
//! of Go's parser, since nothing checks their types.

use gosyntax::ast::{Decl, Expr, Id, Ident, Spec, SpecId, Tree};
use protocol::Range;

use crate::golang::File;

/// Why a name has no place in such a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// The file does not declare the name, which gopls says.
    Undeclared,
    /// gopls dies: the method of `error` is asked for, and the file
    /// does not declare `error` as an interface whose first element
    /// is a method.
    Fatal,
    /// The name is in a mended tree at no place of the file.
    Unplaced,
}

/// An identifier that declares a name, and with it the spec of a
/// type.
type Declaring = (Id<Ident>, Option<SpecId>);

/// The name that the spec `spec` declares as `name`: the type, or the
/// last constant or variable of that name.
fn in_spec(tree: &Tree, src: &[u8], spec: SpecId, name: &[u8]) -> Option<Declaring> {
    let same = |id: &&Id<Ident>| tree.get(**id).name(src) == name;
    match spec.kind() {
        Spec::Value(value) => {
            let names = tree.list(tree.get(value).names);
            names.iter().rfind(same).map(|&id| (id, None))
        }
        Spec::Type(of_type) => {
            let id = tree.get(of_type).name;
            same(&&id).then_some((id, Some(spec)))
        }
        Spec::Import(_) => None,
    }
}

/// The identifier that declares `name` in the scope of the file, as
/// Go's parser resolves objects: the first constant, variable, type
/// or function without a receiver of that name, and with it the spec
/// of a type.
fn declaring(tree: &Tree, src: &[u8], name: &[u8]) -> Option<Declaring> {
    let named = |id: Id<Ident>| tree.get(id).name(src) == name;
    tree.list(tree.file().decls).iter().find_map(|decl| {
        match decl.kind() {
            Decl::Func(func) => {
                let func = tree.get(func);
                // The parser declares no method and no `init`.
                let declared = func.recv.is_none() && name != b"init" && named(func.name);
                declared.then_some((func.name, None))
            }
            Decl::Gen(decl) => {
                let mut specs = tree.list(tree.get(decl).specs).iter();
                specs.find_map(|&spec| in_spec(tree, src, spec, name))
            }
            Decl::Bad(_) => None,
        }
    })
}

/// The name of the first method of the interface that the type spec
/// `spec` declares, where gopls finds one without dying.
fn first_method(tree: &Tree, spec: Option<SpecId>) -> Option<Id<Ident>> {
    let Spec::Type(spec) = spec?.kind() else {
        return None;
    };
    let Expr::InterfaceType(interface) = tree.get(spec).ty.kind() else {
        return None;
    };
    let methods = tree.get(tree.get(interface).methods);
    let first = tree.list(methods.list).first()?;
    tree.list(first.names).first().copied()
}

/// Where `file`, which stands for `builtin.go` or `unsafe.go`,
/// declares `name`, or with `method` where it declares the first
/// method of the interface `name`, which gopls asks of `error`.
///
/// # Errors
///
/// Why there is no such place.
pub fn place(file: &File<'_>, name: &str, method: bool) -> Result<Range, Lost> {
    let tree = file.tree();
    let found = declaring(tree, file.src(), name.as_bytes());
    let id = if method {
        // gopls takes a declaration of another kind for a type spec,
        // and the first element for a method.
        let spec = found.ok_or(Lost::Undeclared)?.1;
        first_method(tree, spec).ok_or(Lost::Fatal)?
    } else {
        found.ok_or(Lost::Undeclared)?.0
    };
    let id = tree.get(id);
    file.range(id.pos, id.end()).ok_or(Lost::Unplaced)
}
