//! The order of the packages of a listing: Go's `PackageList`, and the
//! flags that the steps over that order keep for each package.

use super::package::{Loading, PackageId};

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
