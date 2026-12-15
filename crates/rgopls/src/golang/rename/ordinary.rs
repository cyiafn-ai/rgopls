//! The renaming of a name that is no package: gopls's
//! `renameOrdinary`: the renaming of objects that only their own
//! package names, and of the others what other packages name them by.

use gosyntax::ast::{Expr, Id, Ident, Node, Pos};
use gotypes::{ObjId, ObjKind, Store, VarKind};

use super::super::find::innermost;
use super::super::references::origin;
use super::kinds::global;
use super::{
    Conflict, Edit, Global, Package, Refusal, Renamer, Unbuilt, receivers, renamable, subject,
};

/// What a renaming in one package comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ordinary {
    /// The edits that make it.
    Edits(Vec<Edit>),
    /// The conflicts that the checks found, which stop it.
    Conflicts(Vec<Conflict>),
    /// An embedded field named at its declaration, which renames the
    /// type it names: the place of that type's name in the store's
    /// row, and the length of the name.
    Embedded(Pos, usize),
    /// An object that other packages can name, which the renaming
    /// looks for in each of them.
    Global(Global),
}

/// The renaming to `new` of what the part `part` of the file at `unit`
/// of `package` names.
///
/// # Errors
///
/// gopls's words where it cannot be renamed, and what is not built.
pub fn ordinary(
    package: &Package<'_>,
    unit: usize,
    part: (Pos, Pos),
    new: &str,
) -> Result<Ordinary, Refusal> {
    let store = package.store;
    let at = package
        .units
        .get(unit)
        .ok_or(Refusal::Unbuilt(Unbuilt::Odd))?;
    let tree = at.file.tree();
    let path = innermost(tree, at.file.src().len(), part.0, part.1);
    let mut found =
        subject(at.file, at.info, &path, part, "types.Object").map_err(Refusal::Said)?;
    fields_by_origin(store, &mut found.objects);
    let first = found.objects.first().copied();
    let object = first.and_then(|obj| Some((obj, store.objects.get(obj)?)));
    let Some((obj, object)) = object else {
        return Err(Refusal::Unbuilt(Unbuilt::Odd));
    };
    let name = store.names.get(object.name);
    if name == new {
        return Err(Refusal::Said(format!(
            "old and new names are the same: {new}"
        )));
    }
    renamable(package, unit, &found).map_err(Refusal::Said)?;
    let ident = ident_of(found.node);
    if let (ObjKind::Var { embedded: true, .. }, Some(id)) = (object.kind, ident)
        && let Some(named) = at
            .info
            .use_of(id)
            .and_then(|named| store.objects.get(named))
    {
        return Ok(Ordinary::Embedded(
            named.pos,
            store.names.get(named.name).len(),
        ));
    }
    if let Some(global) = global(store, obj).map_err(Refusal::Unbuilt)? {
        return Ok(Ordinary::Global(global));
    }
    let mut renamer = Renamer::new(*package, name, new);
    if !renamer.check_all(&found.objects) {
        return match renamer.unbuilt {
            Some(unbuilt) => Err(Refusal::Unbuilt(unbuilt)),
            None => Ok(Ordinary::Conflicts(renamer.conflicts)),
        };
    }
    let mut edits = renamer.edits().map_err(Refusal::Unbuilt)?;
    if let Some(id) = ident {
        edits.extend(receivers(package, unit, id, obj, new));
    }
    Ok(Ordinary::Edits(edits))
}

/// Puts in place of each field of `objects` the field it was made
/// from: a field of an instance of a generic type is renamed at its
/// declaration.
fn fields_by_origin(store: &Store, objects: &mut [ObjId]) {
    for obj in objects {
        let field = store.objects.get(*obj).map(|object| object.kind);
        if let Some(ObjKind::Var {
            kind: VarKind::Field,
            ..
        }) = field
        {
            *obj = origin(store, *obj);
        }
    }
}

/// The identifier that `node` is, if it is one.
const fn ident_of(node: Node) -> Option<Id<Ident>> {
    if let Node::Expr(expr) = node
        && let Expr::Ident(id) = expr.kind()
    {
        return Some(id);
    }
    None
}
