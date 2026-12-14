//! What the server tells a hover of the packages around the hovered
//! file: gopls's `findFileInDeps`, `globsMatchPath` and the metadata
//! of a package that a hover shows.

use std::collections::HashSet;
use std::io::Write;

use gosyntax::ast::Pos;
use gotypes::{ObjId, Sizes};

use super::definition::{Lacking, standing_for};
use super::lookup::At;
use crate::golang::hover::{Belongs, Declaring, Hover, Listed, Own, Sources, Standing, Unbuilt};
use crate::load::Module;
use crate::metadata::{Graph, Package, of_arguments};

/// Whether one of the comma-separated `globs` matches the leading
/// elements of the import path `target`: gopls's `globsMatchPath`.
fn globs_match_path(globs: &str, target: &str) -> bool {
    globs
        .split(',')
        .filter(|glob| !glob.is_empty())
        .any(|glob| {
            // A glob of n elements is matched against the first n of the
            // path. A path of fewer cannot match: every slash of a glob
            // matches only a slash.
            let wanted = glob.matches('/').count();
            let prefix = target
                .match_indices('/')
                .nth(wanted)
                .and_then(|(at, _)| target.get(..at))
                .unwrap_or(target);
            golist::match_path(glob.as_bytes(), prefix.as_bytes()).unwrap_or(false)
        })
}

/// The package among `start` and the packages it depends on, first
/// found in the order of their paths, whose compiled files hold
/// `uri`: gopls's `findFileInDeps`.
fn in_deps<'a>(graph: &'a Graph, start: &'a Package, uri: &str) -> Option<&'a Package> {
    let mut seen = HashSet::new();
    let mut todo = vec![start];
    while let Some(package) = todo.pop() {
        if !seen.insert(package.id.as_str()) {
            continue;
        }
        if package
            .compiled_go_files
            .iter()
            .any(|file| file.as_str() == uri)
        {
            return Some(package);
        }
        let deps = package.deps_by_pkg_path.iter().rev();
        todo.extend(deps.filter_map(|(_, id)| graph.package(id.as_str()).map(AsRef::as_ref)));
    }
    None
}

/// What a link writes for the module `module`: gopls's
/// `ResolvedString`, the path and version of what stands in for it.
fn resolved(module: &Module) -> String {
    let used = module.replace.as_deref().unwrap_or(module);
    format!("{}@{}", used.path, used.version)
}

/// What the server knows of the packages around a hovered file, and
/// the URI of that file.
pub struct Around<'a, W>(pub At<'a, W>, pub &'a str);

impl<W> std::fmt::Debug for Around<'_, W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl<W: Write + Send> Sources for Around<'_, W> {
    fn declaring(&self, obj: ObjId) -> Option<Declaring> {
        let At {
            server, view, held, ..
        } = self.0;
        let object = view.typed.store().objects.get(obj)?;
        let placed = view.typed.place(object.pos)?;
        let uri = placed.uri.as_str();
        let file = server.session.go_file(uri).ok()?;
        let package = in_deps(&view.packages.graph, held.package(), uri)?;
        Some(Declaring {
            file,
            pos: Pos::at(u32::try_from(placed.offset).ok()?),
            here: uri == self.1,
            for_test: !package.for_test.as_str().is_empty(),
            module: belongs(package),
        })
    }

    fn private(&self, path: &str) -> bool {
        globs_match_path(&self.0.view.folder.env.goprivate, path)
    }

    fn sizes(&self) -> Sizes {
        self.0.held.package().sizes
    }

    fn built_in(&self, obj: ObjId) -> Standing {
        let At { server, view, .. } = self.0;
        let object = view.typed.store().objects.get(obj).ok_or(Hover::Nothing)?;
        let uri = match standing_for(view, object) {
            Ok(uri) => uri,
            Err(Lacking::Said(error)) => return Err(Hover::Failed(error.into())),
            Err(Lacking::Builtin) => return Err(Hover::Unbuilt(Unbuilt::Builtin)),
        };
        let file = server.session.go_file(uri);
        file.map_err(|error| Hover::Failed(error.into()))
    }

    fn here(&self) -> &str {
        self.1
    }

    fn own(&self) -> Own {
        let package = self.0.held.package();
        Own {
            listed: self.listed(package),
            path: (!of_arguments(package.id.as_str()))
                .then(|| package.pkg_path.as_str().to_owned()),
            module: package.module.as_ref().map(|module| module.path.clone()),
        }
    }

    fn imported(&self, path: &str) -> Option<Listed> {
        let At { view, held, .. } = self.0;
        let import = held
            .package()
            .deps_by_imp_path
            .iter()
            .find(|import| import.path.as_str() == path)?;
        let package = view.packages.graph.package(import.to.as_ref()?.as_str())?;
        Some(self.listed(package))
    }
}

impl<W: Write + Send> Around<'_, W> {
    /// What a hover shows of `package`: its name, the first of its
    /// files with a doc comment on the package clause, and what its
    /// link asks.
    fn listed(&self, package: &Package) -> Listed {
        let session = &self.0.server.session;
        let documented = package.compiled_go_files.iter().find_map(|uri| {
            let file = session.go_file(uri.as_str()).ok()?;
            file.tree().file().doc.is_some().then_some(file)
        });
        Listed {
            name: package.name.clone(),
            documented,
            for_test: !package.for_test.as_str().is_empty(),
            module: belongs(package),
        }
    }
}

/// What the module of `package` is to a link.
fn belongs(package: &Package) -> Belongs {
    match package.module.as_deref() {
        None => Belongs::Nothing,
        Some(module) if module.version.is_empty() => Belongs::Module,
        Some(module) => Belongs::Versioned(module.path.clone(), resolved(module)),
    }
}

#[cfg(test)]
mod tests {
    use super::globs_match_path;

    /// Go's answers for a copy of gopls's `globsMatchPath`: a list of
    /// globs, an import path, and whether one glob matches it.
    /// Globs, a path, and whether gopls finds that they match.
    type Case = (&'static str, &'static str, bool);

    const MATCHED: [Case; 160] = [
        ("", "", false),
        ("", "example.com", false),
        ("", "example.com/defs", false),
        ("", "example.com/defs/lib", false),
        ("", "example.org/defs", false),
        ("", "a", false),
        ("", "a/b", false),
        ("", "/", false),
        ("", "example.com/", false),
        ("", "x/example.com", false),
        (",", "", false),
        (",", "example.com", false),
        (",", "example.com/defs", false),
        (",", "example.com/defs/lib", false),
        (",", "example.org/defs", false),
        (",", "a", false),
        (",", "a/b", false),
        (",", "/", false),
        (",", "example.com/", false),
        (",", "x/example.com", false),
        ("example.com", "", false),
        ("example.com", "example.com", true),
        ("example.com", "example.com/defs", true),
        ("example.com", "example.com/defs/lib", true),
        ("example.com", "example.org/defs", false),
        ("example.com", "a", false),
        ("example.com", "a/b", false),
        ("example.com", "/", false),
        ("example.com", "example.com/", true),
        ("example.com", "x/example.com", false),
        ("example.com/defs", "", false),
        ("example.com/defs", "example.com", false),
        ("example.com/defs", "example.com/defs", true),
        ("example.com/defs", "example.com/defs/lib", true),
        ("example.com/defs", "example.org/defs", false),
        ("example.com/defs", "a", false),
        ("example.com/defs", "a/b", false),
        ("example.com/defs", "/", false),
        ("example.com/defs", "example.com/", false),
        ("example.com/defs", "x/example.com", false),
        ("*.com", "", false),
        ("*.com", "example.com", true),
        ("*.com", "example.com/defs", true),
        ("*.com", "example.com/defs/lib", true),
        ("*.com", "example.org/defs", false),
        ("*.com", "a", false),
        ("*.com", "a/b", false),
        ("*.com", "/", false),
        ("*.com", "example.com/", true),
        ("*.com", "x/example.com", false),
        ("example.com/*", "", false),
        ("example.com/*", "example.com", false),
        ("example.com/*", "example.com/defs", true),
        ("example.com/*", "example.com/defs/lib", true),
        ("example.com/*", "example.org/defs", false),
        ("example.com/*", "a", false),
        ("example.com/*", "a/b", false),
        ("example.com/*", "/", false),
        ("example.com/*", "example.com/", true),
        ("example.com/*", "x/example.com", false),
        ("example.com/defs/lib/x", "", false),
        ("example.com/defs/lib/x", "example.com", false),
        ("example.com/defs/lib/x", "example.com/defs", false),
        ("example.com/defs/lib/x", "example.com/defs/lib", false),
        ("example.com/defs/lib/x", "example.org/defs", false),
        ("example.com/defs/lib/x", "a", false),
        ("example.com/defs/lib/x", "a/b", false),
        ("example.com/defs/lib/x", "/", false),
        ("example.com/defs/lib/x", "example.com/", false),
        ("example.com/defs/lib/x", "x/example.com", false),
        ("a,example.com", "", false),
        ("a,example.com", "example.com", true),
        ("a,example.com", "example.com/defs", true),
        ("a,example.com", "example.com/defs/lib", true),
        ("a,example.com", "example.org/defs", false),
        ("a,example.com", "a", true),
        ("a,example.com", "a/b", true),
        ("a,example.com", "/", false),
        ("a,example.com", "example.com/", true),
        ("a,example.com", "x/example.com", false),
        (",,example.com,", "", false),
        (",,example.com,", "example.com", true),
        (",,example.com,", "example.com/defs", true),
        (",,example.com,", "example.com/defs/lib", true),
        (",,example.com,", "example.org/defs", false),
        (",,example.com,", "a", false),
        (",,example.com,", "a/b", false),
        (",,example.com,", "/", false),
        (",,example.com,", "example.com/", true),
        (",,example.com,", "x/example.com", false),
        ("[", "", false),
        ("[", "example.com", false),
        ("[", "example.com/defs", false),
        ("[", "example.com/defs/lib", false),
        ("[", "example.org/defs", false),
        ("[", "a", false),
        ("[", "a/b", false),
        ("[", "/", false),
        ("[", "example.com/", false),
        ("[", "x/example.com", false),
        ("example.com/[", "", false),
        ("example.com/[", "example.com", false),
        ("example.com/[", "example.com/defs", false),
        ("example.com/[", "example.com/defs/lib", false),
        ("example.com/[", "example.org/defs", false),
        ("example.com/[", "a", false),
        ("example.com/[", "a/b", false),
        ("example.com/[", "/", false),
        ("example.com/[", "example.com/", false),
        ("example.com/[", "x/example.com", false),
        ("*", "", true),
        ("*", "example.com", true),
        ("*", "example.com/defs", true),
        ("*", "example.com/defs/lib", true),
        ("*", "example.org/defs", true),
        ("*", "a", true),
        ("*", "a/b", true),
        ("*", "/", true),
        ("*", "example.com/", true),
        ("*", "x/example.com", true),
        ("*/*", "", false),
        ("*/*", "example.com", false),
        ("*/*", "example.com/defs", true),
        ("*/*", "example.com/defs/lib", true),
        ("*/*", "example.org/defs", true),
        ("*/*", "a", false),
        ("*/*", "a/b", true),
        ("*/*", "/", true),
        ("*/*", "example.com/", true),
        ("*/*", "x/example.com", true),
        ("example.co?", "", false),
        ("example.co?", "example.com", true),
        ("example.co?", "example.com/defs", true),
        ("example.co?", "example.com/defs/lib", true),
        ("example.co?", "example.org/defs", false),
        ("example.co?", "a", false),
        ("example.co?", "a/b", false),
        ("example.co?", "/", false),
        ("example.co?", "example.com/", true),
        ("example.co?", "x/example.com", false),
        ("example.com/", "", false),
        ("example.com/", "example.com", false),
        ("example.com/", "example.com/defs", false),
        ("example.com/", "example.com/defs/lib", false),
        ("example.com/", "example.org/defs", false),
        ("example.com/", "a", false),
        ("example.com/", "a/b", false),
        ("example.com/", "/", false),
        ("example.com/", "example.com/", true),
        ("example.com/", "x/example.com", false),
        ("/", "", false),
        ("/", "example.com", false),
        ("/", "example.com/defs", false),
        ("/", "example.com/defs/lib", false),
        ("/", "example.org/defs", false),
        ("/", "a", false),
        ("/", "a/b", false),
        ("/", "/", true),
        ("/", "example.com/", false),
        ("/", "x/example.com", false),
    ];

    #[test]
    fn private_paths_are_those_gopls_finds() {
        for (globs, target, matched) in MATCHED {
            assert_eq!(
                globs_match_path(globs, target),
                matched,
                "{globs:?} {target:?}"
            );
        }
    }
}
