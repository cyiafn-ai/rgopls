//! Where the checker gets the packages a file imports: the importer
//! of gopls's `typesConfig`, which answers from the packages the `go`
//! command listed.

use gocheck::Importer;
use gosyntax::literal::quote;
use gotypes::{PkgId, Store};

use crate::metadata::{Package, of_arguments};
use crate::views::ViewType;

/// The package an import path stands for, or why there is none.
type Imported = Result<PkgId, String>;

/// An import path as the sources write it, with what it stands for.
type Known = (Box<str>, Imported);

/// The package behind each import path of one package, or why there
/// is none.
#[derive(Debug, Default)]
pub struct Imports {
    /// The paths as the sources write them, in order.
    found: Vec<Known>,
}

impl Importer for Imports {
    fn import(&self, _: &mut Store, path: &str, _: &str) -> Imported {
        let found = self
            .found
            .binary_search_by(|(known, _)| (**known).cmp(path));
        let found = found.ok().and_then(|place| self.found.get(place));
        // The `go` command may say nothing of an import whose
        // declaration is broken.
        found.map_or_else(
            || Err(format!("missing metadata for import of {}", quote(path))),
            |(_, package)| package.clone(),
        )
    }
}

/// gopls's words for a package that `from` imports as `path` and that
/// the `go` command did not find, in a view of the kind `kind`: its
/// `missingPkgError`.
fn missing(from: &str, path: &str, kind: ViewType) -> String {
    let path = quote(path);
    match kind {
        ViewType::GoMod | ViewType::GoWork if of_arguments(from) => {
            "current file is not included in a workspace module".to_owned()
        }
        ViewType::GoMod | ViewType::GoWork => {
            format!("no required module provides package {path}")
        }
        ViewType::AdHoc => format!("cannot find package {path} in GOROOT"),
        ViewType::GoPackagesDriver => format!("go/packages driver could not load {path}"),
        ViewType::Gopath => format!("cannot find package {path} in GOROOT or GOPATH"),
    }
}

/// Whether the package at the path `from` may import the one at `to`.
///
/// It may not when `to` is internal to another tree: gopls's
/// `IsValidImport`, which asks whether `from` starts with what stands
/// before the last `/internal/` of `to`.
#[must_use]
pub fn allowed(from: &str, to: &str, kind: ViewType) -> bool {
    if kind == ViewType::GoPackagesDriver {
        return true;
    }
    let Some(at) = to.rfind("/internal/") else {
        return true;
    };
    of_arguments(from) || to.get(..at).is_some_and(|tree| from.starts_with(tree))
}

impl Imports {
    /// The imports of `package` in a view of the kind `kind`. `checked`
    /// answers the package of the store for an imported package, by
    /// its place among the imports, or nothing where there is none: a
    /// package the graph lacks, and one in a ring of imports.
    pub fn of<'a, F>(package: &Package, kind: ViewType, checked: F) -> Self
    where
        F: Fn(usize) -> Option<(PkgId, &'a Package)>,
    {
        let from = package.pkg_path.as_str();
        let found = package.deps_by_imp_path.iter().enumerate();
        let found = found.map(|(place, import)| {
            let path = import.path.as_str();
            let answer = match checked(place) {
                None => Err(missing(package.id.as_str(), path, kind)),
                Some((_, to)) if !allowed(from, to.pkg_path.as_str(), kind) => {
                    Err(format!("invalid use of internal package {}", quote(path)))
                }
                Some((pkg, _)) => Ok(pkg),
            };
            (Box::<str>::from(path), answer)
        });
        let mut found: Vec<_> = found.collect();
        found.sort_by(|(one, _), (other, _)| one.cmp(other));
        Self { found }
    }
}
