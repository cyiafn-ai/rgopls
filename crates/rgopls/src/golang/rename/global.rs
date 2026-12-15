//! The renaming in one package of objects that other packages name:
//! the body of gopls's loop in `renameExported`, which finds the
//! objects by their paths and renames them with `renameObjects`.

use std::collections::{HashSet, VecDeque};

use gotypes::{ObjId, PkgId, Store};

use super::super::objectpath;
use super::{Conflict, Edit, Package, Renamer, Target, Unbuilt};

/// What a renaming comes to in one package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Across {
    /// The edits of the package, and the objects that the renaming
    /// takes along, which other packages may name too.
    Edits(Vec<Edit>, Vec<Target>),
    /// The conflicts that stop the renaming.
    Conflicts(Vec<Conflict>),
}

/// The package that `package` sees for the path `path`: itself or one
/// it imports through any number of packages, gopls's
/// `DependencyTypes`.
fn dependency(store: &Store, package: PkgId, path: &str) -> Option<PkgId> {
    let mut seen = HashSet::from([package]);
    let mut ahead = VecDeque::from([package]);
    while let Some(at) = ahead.pop_front() {
        let pkg = store.packages.get(at)?;
        if store.names.get(pkg.path) == path {
            return Some(at);
        }
        let imports = pkg.imports.iter().copied();
        ahead.extend(imports.filter(|&import| seen.insert(import)));
    }
    None
}

/// The renaming to `new` in `package` of the objects that `targets`
/// name there. A package that sees none of them has no edits.
///
/// # Errors
///
/// What is not built.
pub fn across(package: &Package<'_>, targets: &[Target], new: &str) -> Result<Across, Unbuilt> {
    let store = package.store;
    let found = targets.iter().filter_map(|target| {
        let dependency = dependency(store, package.pkg, &target.package)?;
        objectpath::object(store, dependency, &target.path)
    });
    let objects: Vec<ObjId> = found.collect();
    let Some(first) = objects.first().and_then(|&obj| store.objects.get(obj)) else {
        return Ok(Across::Edits(Vec::new(), Vec::new()));
    };
    let mut renamer = Renamer::new(*package, store.names.get(first.name), new);
    if !renamer.check_all(&objects) {
        return match renamer.unbuilt {
            Some(unbuilt) => Err(unbuilt),
            None => Ok(Across::Conflicts(renamer.conflicts)),
        };
    }
    let edits = renamer.edits()?;
    let more = renamer.objects.iter().filter_map(|&obj| {
        let path = objectpath::of(store, obj).ok()??;
        let pkg = store.packages.get(store.objects.get(obj)?.pkg?)?;
        Some(Target {
            package: store.names.get(pkg.path).to_owned(),
            path,
        })
    });
    Ok(Across::Edits(edits, more.collect()))
}
