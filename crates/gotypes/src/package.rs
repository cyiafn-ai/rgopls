//! Go's `Package`.

use crate::id::{PkgId, ScopeId};
use crate::names::Name;

/// A package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// The import path.
    pub path: Name,
    /// The name in the package clause.
    pub name: Name,
    /// The scope of the package.
    pub scope: ScopeId,
    /// The packages it imports.
    pub imports: Box<[PkgId]>,
    /// Whether its scope has every exported object.
    pub complete: bool,
    /// Whether it stands for a package that could not be loaded, so that
    /// a name missing in it is no error.
    pub fake: bool,
    /// The lowest Go version the package needs, or the empty name.
    pub go_version: Name,
}

/// The packages of a store.
#[derive(Debug, Default)]
pub struct Packages {
    /// Every package.
    list: Vec<Package>,
}

impl Packages {
    /// The package `id` names, if it is of this store.
    #[must_use]
    pub fn get(&self, id: PkgId) -> Option<&Package> {
        self.list.get(id.index())
    }

    /// The package `id` names, to change it.
    pub fn get_mut(&mut self, id: PkgId) -> Option<&mut Package> {
        self.list.get_mut(id.index())
    }

    /// Adds a package. When the arena is full the answer is the first
    /// package.
    pub fn push(&mut self, package: Package) -> PkgId {
        PkgId::at(self.list.len()).map_or(PkgId::FIRST, |id| {
            self.list.push(package);
            id
        })
    }

    /// How many packages there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.list.len()
    }

    /// Whether there is no package.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}
