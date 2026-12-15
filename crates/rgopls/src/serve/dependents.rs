//! The packages that can name an object of a package: gopls's
//! reverse dependencies (`addRdeps` in `internal/golang/references.go`),
//! and the order to check them in.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use super::packages::Packages;
use crate::metadata::{Id, Package};

/// Adds to `scope` the user's own packages among those that
/// import the package `id`, or with `transitive` among those that
/// import it through any number of packages: gopls's `addRdeps`.
pub fn of<'a>(packages: &'a Packages, id: &Id, transitive: bool, scope: &mut BTreeSet<&'a Id>) {
    walk(packages, id, transitive, scope, |id| packages.works_on(id));
}

/// Adds to `scope` the packages that import the package `id`, or
/// with `transitive` those that import it through any number of
/// packages, the user's own or not: gopls's
/// `Snapshot.ReverseDependencies`.
pub fn reverse<'a>(
    packages: &'a Packages,
    id: &Id,
    transitive: bool,
    scope: &mut BTreeSet<&'a Id>,
) {
    walk(packages, id, transitive, scope, |_| true);
}

/// Adds to `scope` the packages that import the package `id` and
/// that `kept` keeps.
fn walk<'a, K: Fn(&Id) -> bool>(
    packages: &'a Packages,
    id: &Id,
    transitive: bool,
    scope: &mut BTreeSet<&'a Id>,
    kept: K,
) {
    let mut seen = HashSet::new();
    let mut ahead: Vec<&Arc<Package>> = packages.graph.imported_by(id.as_str()).collect();
    while let Some(importer) = ahead.pop() {
        if !seen.insert(&importer.id) {
            continue;
        }
        if kept(&importer.id) {
            scope.insert(&importer.id);
        }
        if transitive {
            ahead.extend(packages.graph.imported_by(importer.id.as_str()));
        }
    }
}

/// A package with the number of its imports that were looked at.
type Open<'a> = (&'a Arc<Package>, usize);

/// The packages `scope` in an order in which each comes after
/// those it imports, through whatever packages, and once.
pub fn imports_first(packages: &Packages, scope: &BTreeSet<&Id>) -> Vec<Arc<Package>> {
    let mut ordered = Vec::with_capacity(scope.len());
    let mut seen: HashSet<&Id> = HashSet::new();
    let mut open: Vec<Open<'_>> = Vec::new();
    for &id in scope {
        open.extend(
            packages
                .graph
                .package(id.as_str())
                .map(|package| (package, 0)),
        );
        while let Some((package, at)) = open.pop() {
            if at == 0 && !seen.insert(&package.id) {
                continue;
            }
            let Some(import) = package.deps_by_imp_path.get(at) else {
                let wanted = scope.contains(&package.id);
                ordered.extend(wanted.then(|| Arc::clone(package)));
                continue;
            };
            open.push((package, at + 1));
            let to = import.to.as_ref();
            open.extend(to.and_then(|to| Some((packages.graph.package(to.as_str())?, 0))));
        }
    }
    ordered
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use super::{imports_first, of};
    use crate::metadata::{Graph, Id, Import, Package, PkgPath};
    use crate::serve::packages::Packages;

    /// The packages that import a package are the user's own among
    /// its direct importers, or among all that reach it; and a search
    /// goes through them imports first, each once.
    #[test]
    fn the_packages_to_search_come_after_those_they_import() {
        let id = |name: &str| Id::of(&Arc::from(name));
        let package = |name: &str, imports: &[&str]| {
            let mut package = Package::plain(name, "", &[]);
            for to in imports {
                package.deps_by_imp_path.push(Import {
                    path: (*to).into(),
                    to: Some(id(to)),
                });
                let path = PkgPath::of(&Arc::from(*to));
                package.deps_by_pkg_path.push((path, id(to)));
            }
            package
        };
        // `top` and `side` reach `lib` through `mid`, `side` also
        // directly, and `dep` is no package of the user.
        let listed = vec![
            package("lib", &[]),
            package("dep", &["lib"]),
            package("mid", &["lib", "dep"]),
            package("side", &["mid", "lib"]),
            package("top", &["side", "mid"]),
        ];
        let own = ["lib", "mid", "side", "top"];
        let own = own
            .iter()
            .map(|name| (id(name), PkgPath::of(&Arc::from(*name))));
        let kept = Packages {
            graph: Graph::default().with(listed),
            workspace: own.collect(),
            ..Packages::default()
        };
        let lib = id("lib");
        let names = |scope: &BTreeSet<&Id>| -> Vec<String> {
            let ordered = imports_first(&kept, scope);
            ordered
                .iter()
                .map(|package| package.id.as_str().to_owned())
                .collect()
        };
        let mut direct = BTreeSet::new();
        of(&kept, &lib, false, &mut direct);
        assert_eq!(names(&direct), ["mid", "side"]);
        let mut all = BTreeSet::new();
        of(&kept, &lib, true, &mut all);
        assert_eq!(names(&all), ["mid", "side", "top"]);
        // The order is that of the imports, whatever the IDs say.
        let (side, top, mid) = (id("side"), id("top"), id("mid"));
        let scope = BTreeSet::from([&top, &side, &mid]);
        assert_eq!(names(&scope), ["mid", "side", "top"]);
    }
}
