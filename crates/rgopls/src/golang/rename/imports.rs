//! The renaming of the name that a file gives an import without a
//! name of its own, after the package it imports is renamed: the
//! second pass of gopls's `renameImports`.

use gosyntax::ast::{Id, ImportSpec};

use super::{Conflict, Edit, Package, Renamer, Unbuilt};

/// What renaming the name of an import comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Imported {
    /// The edits that make it.
    Edits(Vec<Edit>),
    /// The conflicts that the checks found, which stop it.
    Conflicts(Vec<Conflict>),
}

/// The name that the file at `unit` of `package` can give a package
/// named `new`: `new`, or else the first of `new1`, `new2` and so on
/// that neither the file's scope nor the package's holds.
fn free_name(package: &Package<'_>, unit: usize, new: &str) -> String {
    let store = package.store;
    let file = package.units.get(unit).and_then(|unit| unit.info.scope());
    let scope = store.packages.get(package.pkg).map(|pkg| pkg.scope);
    let taken = |name: &str| {
        store.names.find(name).is_some_and(|name| {
            [file, scope]
                .into_iter()
                .flatten()
                .any(|scope| store.scopes.lookup(scope, name).is_some())
        })
    };
    let mut local = new.to_owned();
    let mut tries = 0_u32;
    while taken(&local) {
        tries += 1;
        local = format!("{new}{tries}");
    }
    local
}

/// The renaming of what the import `spec` of the file at `unit` of
/// `package` names it by, to `new` or a name made from it that is
/// free, where `spec` has no name of its own.
///
/// # Errors
///
/// What is not built.
pub fn imported(
    package: &Package<'_>,
    unit: usize,
    spec: Id<ImportSpec>,
    new: &str,
) -> Result<Imported, Unbuilt> {
    let store = package.store;
    let at = package.units.get(unit).ok_or(Unbuilt::Odd)?;
    let obj = at.info.import(spec).ok_or(Unbuilt::Odd)?;
    let object = store.objects.get(obj).ok_or(Unbuilt::Odd)?;
    let local = free_name(package, unit, new);
    let mut renamer = Renamer::new(*package, store.names.get(object.name), &local);
    if !renamer.check_all(&[obj]) {
        return match renamer.unbuilt {
            Some(unbuilt) => Err(unbuilt),
            None => Ok(Imported::Conflicts(renamer.conflicts)),
        };
    }
    let mut edits = renamer.edits()?;
    if local == new {
        // The first edit gives the import the name, which it needs no
        // more: gopls drops the change that comes first in the file.
        edits.sort_by_key(|edit| (edit.unit != unit, edit.start, edit.end));
        if !edits.is_empty() {
            edits.remove(0);
        }
    }
    Ok(Imported::Edits(edits))
}
