//! One listing from the patterns to the packages in the order `go list`
//! prints them: what Go's `list` command does around the two walks.

use std::collections::BTreeSet;

use gobuild::List;

use super::checks::no_go_text;
use super::files::Files;
use super::gomod::Module;
use super::load::{load_root, resolve_tests};
use super::loader::{Loaded, Loader};
use super::needs::{NeedsGo, Step};
use super::package::{Build, Compiled, ErrorId, Loading, Mapped, Package, PackageError, PackageId};
use super::print::write_package;
use super::request::Request;
use super::resolve::resolve;
use super::roots::{MatchFault, Matched, matches};
use super::session::Session;

/// What `go list` answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    /// The packages, in the order `go list` prints them: every package
    /// after the ones it imports.
    pub packages: Vec<Package>,
    /// The errors that the packages name.
    pub errors: Vec<PackageError>,
    /// The main module.
    pub module: Module,
    /// What `go list` writes to its standard error.
    pub warnings: String,
}

impl Listing {
    /// The error `id`.
    #[must_use]
    pub fn error(&self, id: ErrorId) -> Option<&PackageError> {
        self.errors.get(id.0)
    }

    /// The packages as `go list -json` prints them.
    #[must_use]
    pub fn json(&self) -> String {
        let mut out = String::new();
        for package in &self.packages {
            write_package(&mut out, package, &self.module, |id| self.error(id));
        }
        out
    }
}

/// Answers the request as `go list` does, reading through `files`.
///
/// # Errors
///
/// The reason why only the `go` command can answer.
pub fn list<F: Files>(files: &F, request: &Request<'_>) -> Result<Listing, NeedsGo> {
    if request.tests {
        return Err(NeedsGo::Tests);
    }
    let mut session = Session::new(files, request)?;
    let matches = matches(&mut session)?;
    let asked: Vec<Box<str>> = matches
        .iter()
        .flat_map(|matched| matched.packages.iter().cloned())
        .collect();
    let graph = resolve(&mut session, &asked)?;
    let mut loader = Loader::new(&mut session, &graph);
    let mut roots = Roots::default();
    for matched in &matches {
        roots.load(&mut loader, matched)?;
    }
    let order = post_order(loader.packages(), &roots.ids);
    for id in &order {
        resolve_tests(&mut loader, *id)?;
    }
    let Loaded {
        mut packages,
        mut errors,
    } = loader.done();
    build(&mut packages, &mut errors, &order)?;
    for id in &order {
        if let Some(package) = packages.get_mut(id.0) {
            package.public.dep_only = !roots.is_root(*id);
        }
    }
    let mut listed = Vec::with_capacity(order.len());
    for id in &order {
        listed.extend(
            packages
                .get_mut(id.0)
                .map(|package| std::mem::take(&mut package.public)),
        );
    }
    Ok(Listing {
        packages: listed,
        errors,
        module: session.module,
        warnings: roots.warnings,
    })
}

/// What `go list` does once the packages are loaded: the build that
/// `-compiled` asks for, as far as it goes without a tool, then the
/// imports and the errors of the packages each one needs. `order` has
/// every package after the ones it imports.
fn build(
    packages: &mut [Loading],
    errors: &mut Vec<PackageError>,
    order: &[PackageId],
) -> Step<()> {
    let is_built = built(packages, order);
    let mut failed = vec![true; packages.len()];
    for id in order {
        let deps = deps_of(packages, *id).to_vec();
        let Some(package) = packages.get_mut(id.0) else {
            continue;
        };
        // The build of a package does not start when one it needs failed.
        let is_started = is_set(&is_built, *id) && !deps.iter().any(|dep| is_set(&failed, *dep));
        if is_started && package.public.error.is_none() && !has_go_files(package) {
            // The build finds nothing to compile.
            errors.push(PackageError {
                err: no_go_text(&package.public).into(),
                ..PackageError::default()
            });
            package.public.error = Some(ErrorId(errors.len().saturating_sub(1)));
        }
        let has_failed =
            package.public.error.is_some() || deps.iter().any(|dep| is_set(&failed, *dep));
        if let Some(slot) = failed.get_mut(id.0) {
            *slot = has_failed;
        }
        if !has_failed {
            needs_tools(package)?;
        }
        package.public.compiled = compiled(package, has_failed);
        finish_imports(package);
        let found = deps_errors(packages, errors, &deps);
        if let Some(package) = packages.get_mut(id.0) {
            package.public.deps_errors = found;
        }
    }
    Ok(())
}

/// The packages of the command line.
#[derive(Default)]
struct Roots {
    /// The packages, each once, in the order of the patterns.
    ids: Vec<PackageId>,
    /// Whether the package at each place is one of them.
    marks: Vec<bool>,
    /// What `go list` warns of.
    warnings: String,
}

impl Roots {
    /// Whether the package `id` is of the command line.
    fn is_root(&self, id: PackageId) -> bool {
        is_set(&self.marks, id)
    }

    /// Adds `id` unless it is there.
    fn add(&mut self, id: PackageId) {
        if !mark(&mut self.marks, id) {
            self.ids.push(id);
        }
    }

    /// Loads the packages of one pattern, and adds the package that
    /// `go list` makes up for a pattern with an error.
    fn load<F: Files>(&mut self, loader: &mut Loader<'_, '_, F>, matched: &Matched) -> Step<()> {
        for path in &matched.packages {
            let id = load_root(loader, path)?;
            self.add(id);
        }
        let pattern = &matched.pattern.text;
        match &matched.fault {
            Some(fault) => {
                let (dir, text) = match fault {
                    MatchFault::NoGo(dir) => (dir.clone(), format!("no Go files in {dir}")),
                    MatchFault::Other(text) if matched.pattern.is_literal() => {
                        (Box::default(), text.to_string())
                    }
                    MatchFault::Other(text) => {
                        (Box::default(), format!("pattern {pattern}: {text}"))
                    }
                };
                let id = loader.add_fault(pattern, dir, text);
                self.add(id);
            }
            None if matched.packages.is_empty() => {
                let quoted = gosyntax::literal::quote(pattern);
                self.warnings.push_str("go: warning: ");
                self.warnings.push_str(&quoted);
                self.warnings.push_str(" matched no packages\n");
            }
            None => {}
        }
        Ok(())
    }
}

/// Whether the flag of the package `id` is set.
fn is_set(flags: &[bool], id: PackageId) -> bool {
    flags.get(id.0).copied().unwrap_or(false)
}

/// Sets the flag of the package `id` and says whether it was set.
fn mark(flags: &mut Vec<bool>, id: PackageId) -> bool {
    if flags.len() <= id.0 {
        flags.resize(id.0 + 1, false);
    }
    flags
        .get_mut(id.0)
        .is_some_and(|flag| std::mem::replace(flag, true))
}

/// The packages that the package `id` imports, once they were all
/// loaded.
fn deps_of(packages: &[Loading], id: PackageId) -> &[PackageId] {
    let package = packages.get(id.0);
    package
        .and_then(|package| package.deps.as_deref())
        .unwrap_or_default()
}

/// Go's `PackageList`: `roots` and everything they import, every package
/// after the ones it imports.
fn post_order(packages: &[Loading], roots: &[PackageId]) -> Vec<PackageId> {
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

/// Refuses a package whose build runs a check or a tool that is not
/// done here.
fn needs_tools(package: &Loading) -> Step<()> {
    let path = || package.public.import_path.clone();
    match package.build {
        Build::ChecksGoDebug => Err(NeedsGo::GoDebug(path())),
        Build::Lists if package.public.uses_swig() => Err(NeedsGo::Swig(path())),
        Build::BinaryOnly | Build::Lists => Ok(()),
    }
}

/// Whether `package` has a Go file for the compiler.
fn has_go_files(package: &Loading) -> bool {
    package.public.listed(List::Go).next().is_some() || package.public.uses_cgo()
}

/// The packages that the build of `go list -compiled` looks at beyond
/// the ones with Go files: whatever one of those imports.
fn built(packages: &[Loading], order: &[PackageId]) -> Vec<bool> {
    let mut is_built = Vec::new();
    for id in order {
        if packages.get(id.0).is_some_and(has_go_files) {
            for dep in deps_of(packages, *id) {
                mark(&mut is_built, *dep);
            }
        }
    }
    is_built
}

/// What `go list -compiled` says is compiled of `package`. Go compiles
/// nothing of a package that has an error or needs one that has.
fn compiled(package: &Loading, has_failed: bool) -> Compiled {
    let is_known = package.standard && matches!(&*package.public.import_path, "unsafe" | "builtin");
    if has_failed || is_known || package.build == Build::BinaryOnly || !has_go_files(package) {
        Compiled::Nothing
    } else if package.public.uses_cgo() || package.public.uses_swig() {
        Compiled::Cgo
    } else {
        Compiled::GoFiles
    }
}

/// Adds the imports that only the compiler needs, and notes the imports
/// that stand for a package of another path.
fn finish_imports(package: &mut Loading) {
    let compiled = package.compiled_imports.iter().cloned();
    package.public.imports.extend(compiled);
    let written = package.raw_imports.iter().chain(&package.compiled_imports);
    let mut map: Vec<Mapped> = written
        .zip(&package.public.imports)
        .filter(|(written, resolved)| written != resolved)
        .map(|(written, resolved)| Mapped {
            written: written.clone(),
            resolved: resolved.clone(),
        })
        .collect();
    map.sort();
    package.public.import_map = map;
}

/// Go's `collectDepsErrors`: the errors of the packages `deps` and of
/// the ones they need. Go leaves errors of one package in no order, so
/// those are in an order of ours.
fn deps_errors(packages: &[Loading], errors: &[PackageError], deps: &[PackageId]) -> Vec<ErrorId> {
    let mut found = BTreeSet::new();
    for dep in deps.iter().filter_map(|dep| packages.get(dep.0)) {
        found.extend(dep.public.error);
        found.extend(dep.public.deps_errors.iter().copied());
    }
    let mut sorted: Vec<ErrorId> = found.into_iter().collect();
    sorted.sort_by_cached_key(|id| {
        let error = errors.get(id.0);
        let stack = error.map_or(&[][..], |error| &error.import_stack);
        let text = error.map_or("", |error| &error.err);
        let pos = error.map_or("", |error| &error.pos);
        let last = stack.last().map_or("", |last| &**last);
        let first = if stack.is_empty() { text } else { last };
        (!stack.is_empty(), first, pos, text, stack)
    });
    sorted
}
