//! The renaming of a name that is no package: gopls's
//! `renameOrdinary` for objects that only their own package names.

use gosyntax::ast::{Expr, Id, Ident, Node, Pos};
use gotypes::{ObjKind, VarKind};

use super::super::find::innermost;
use super::super::references::origin;
use super::kinds::named_outside;
use super::{Conflict, Edit, Package, Refusal, Renamer, Unbuilt, receivers, renamable, subject};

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
    for obj in &mut found.objects {
        let field = store.objects.get(*obj).map(|object| object.kind);
        if let Some(ObjKind::Var {
            kind: VarKind::Field,
            ..
        }) = field
        {
            *obj = origin(store, *obj);
        }
    }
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
    if named_outside(store, obj).map_err(Refusal::Unbuilt)? {
        return Err(Refusal::Unbuilt(Unbuilt::Exported));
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

/// The identifier that `node` is, if it is one.
const fn ident_of(node: Node) -> Option<Id<Ident>> {
    if let Node::Expr(expr) = node
        && let Expr::Ident(id) = expr.kind()
    {
        return Some(id);
    }
    None
}
