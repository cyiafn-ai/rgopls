//! The order of the packages of a listing: Go's `PackageList`, and the
//! flags that the steps over that order keep for each package.

use super::package::{Loading, PackageError, PackageId};

/// Whether the flag of the package `id` is set.
pub fn is_set(flags: &[bool], id: PackageId) -> bool {
    flags.get(id.0).copied().unwrap_or(false)
}

/// Sets the flag of the package `id` and says whether it was set.
pub fn mark(flags: &mut Vec<bool>, id: PackageId) -> bool {
    if flags.len() <= id.0 {
        flags.resize(id.0 + 1, false);
    }
    flags
        .get_mut(id.0)
        .is_some_and(|flag| std::mem::replace(flag, true))
}

/// Gives the flag of the package `id` the value `value`, where `flags`
/// has one for it.
fn set(flags: &mut [bool], id: PackageId, value: bool) {
    if let Some(flag) = flags.get_mut(id.0) {
        *flag = value;
    }
}

/// The packages that the package `id` imports, once they were all
/// loaded.
pub fn deps_of(packages: &[Loading], id: PackageId) -> &[PackageId] {
    let package = packages.get(id.0);
    package
        .and_then(|package| package.deps.as_deref())
        .unwrap_or_default()
}

/// Go's `PackageList`: `roots` and everything they import, every package
/// after the ones it imports.
pub fn post_order(packages: &[Loading], roots: &[PackageId]) -> Vec<PackageId> {
    let mut seen = Vec::new();
    let mut order = Vec::with_capacity(packages.len());
    let mut walk: Vec<(PackageId, usize)> = Vec::new();
    for root in roots {
        if !mark(&mut seen, *root) {
            walk.push((*root, 0));
        }
        while let Some((id, next)) = walk.last().copied() {
            let Some(dep) = deps_of(packages, id).get(next).copied() else {
                order.push(id);
                walk.pop();
                continue;
            };
            if let Some(top) = walk.last_mut() {
                top.1 = next + 1;
            }
            if !mark(&mut seen, dep) {
                walk.push((dep, 0));
            }
        }
    }
    order
}

/// Whether the error of `package` is one of an import cycle, which Go
/// marks with `IsImportCycle`.
pub fn is_cyclic(package: &Loading, errors: &[PackageError]) -> bool {
    let error = package.public.error.and_then(|id| errors.get(id.0));
    error.is_some_and(|error| error.is_cycle)
}

/// The build of `go list -compiled` on its way through the imports.
#[derive(Debug, Default)]
struct Building {
    /// The packages it has come to.
    seen: Vec<bool>,
    /// The packages it is in the middle of, with the place of the import
    /// it follows next.
    walk: Vec<(PackageId, usize)>,
    /// A flag for each package of `walk`.
    entered: Vec<bool>,
}

impl Building {
    /// Comes to the package `id` and says whether the build is in the
    /// middle of it already.
    fn enter(&mut self, id: PackageId) -> bool {
        if is_set(&self.entered, id) {
            return true;
        }
        if !mark(&mut self.seen, id) {
            mark(&mut self.entered, id);
            self.walk.push((id, 0));
        }
        false
    }

    /// Whether the build that starts at `root` comes back to a package
    /// it is in the middle of. `followed` has the imports it follows
    /// from a package.
    fn returns<'p>(
        &mut self,
        root: PackageId,
        followed: impl Fn(PackageId) -> &'p [PackageId],
    ) -> bool {
        let mut entering = Some(root);
        loop {
            if entering.take().is_some_and(|id| self.enter(id)) {
                return true;
            }
            let Some(top) = self.walk.last_mut() else {
                return false;
            };
            let (id, next) = *top;
            top.1 = next + 1;
            entering = followed(id).get(next).copied();
            if entering.is_none() {
                set(&mut self.entered, id, false);
                self.walk.pop();
            }
        }
    }
}

/// Whether the imports of the packages in `order` close a cycle that
/// has no package with the error of an import cycle on it. The build
/// of `go list -compiled` follows the imports of every package but
/// those with that error, and remembers a package only once it is
/// through with it, so such a cycle is one it never leaves.
pub fn has_open_cycle(packages: &[Loading], errors: &[PackageError], order: &[PackageId]) -> bool {
    let followed = |id: PackageId| {
        let stops = packages
            .get(id.0)
            .is_some_and(|package| is_cyclic(package, errors));
        if stops {
            &[][..]
        } else {
            deps_of(packages, id)
        }
    };
    let mut building = Building::default();
    order.iter().any(|root| building.returns(*root, followed))
}
