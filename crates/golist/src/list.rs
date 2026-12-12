//! One listing from the patterns to the packages in the order `go list`
//! prints them: what Go's `list` command does around the two walks.

use std::collections::{BTreeMap, BTreeSet};

use gobuild::List;

use super::checks::no_go_text;
use super::files::Files;
use super::godebug::build_error;
use super::gomod::Module;
use super::gopathmatch;
use super::load::{load_import, load_named};
use super::loader::{Import, Loaded, Loader};
use super::modinfo::{Required, describe_all};
use super::named::{Asked, first_walk, not_go};
use super::needs::{NeedsGo, Step};
use super::order::{deps_of, has_open_cycle, is_cyclic, is_set, mark, post_order};
use super::package::{Build, Compiled, ErrorId, Loading, Mapped, Package, PackageError, PackageId};
use super::print::{Owners, write_package};
use super::recompile::{TestSet, no_copy_of_a_cycle};
use super::request::Request;
use super::resolve::{Graph, resolve, resolve_tests};
use super::roots::{self, MatchFault, Matched};
use super::session::Session;
use super::variants::add_tests;

/// What `go list` answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    /// The packages, in the order `go list` prints them: every package
    /// after the ones it imports.
    pub packages: Vec<Package>,
    /// The errors that the packages name.
    pub errors: Vec<PackageError>,
    /// The main modules: one, or those of a `go.work` file in its
    /// order. A listing without modules has none: with GO111MODULE
    /// `off`, or `auto` and neither a `go.mod` nor a `go.work` file.
    pub modules: Vec<Module>,
    /// The modules of the module cache that packages are in.
    pub required: Vec<Required>,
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
        let owners = Owners {
            mains: &self.modules,
            required: &self.required,
        };
        for package in &self.packages {
            write_package(&mut out, package, owners, |id| self.error(id));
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
    let mut session = Session::new(files, request)?;
    if let Asked::NotGo(name) = &session.asked {
        return Ok(not_go(name, session.warnings));
    }
    let Start { matches, graph } = Start::find(&mut session)?;
    let is_named = matches!(session.asked, Asked::Files(_));
    let mut loader = Loader::new(&mut session, graph.as_ref());
    let mut roots = Roots::default();
    for matched in &matches {
        roots.load(&mut loader, matched)?;
    }
    if is_named {
        let id = load_named(&mut loader)?;
        roots.add(id);
    }
    if request.tests {
        roots.add_tests(&mut loader)?;
    }
    let order = post_order(loader.packages(), &roots.ids);
    for id in &order {
        let package = loader.packages.get_mut(id.0).ok_or(NeedsGo::Internal)?;
        resolve_tests(loader.session, loader.graph, package)?;
    }
    let Loaded {
        mut packages,
        mut errors,
    } = loader.done();
    if session.mains.is_empty() && has_open_cycle(&packages, &errors, &order) {
        // Only without modules does a package lose the error of its
        // cycle, to the one for an import path that is not clean.
        return Err(NeedsGo::EndlessBuild);
    }
    let required = describe_all(&mut session, &mut packages, &order)?;
    build(&mut session, &mut packages, &mut errors, &order)?;
    name_for_tests(&mut packages, &order);
    for id in &order {
        let found = deps_errors(&packages, &errors, deps_of(&packages, *id));
        if let Some(package) = packages.get_mut(id.0) {
            package.public.dep_only = !roots.is_root(*id);
            package.public.import_map = import_map(package);
            package.public.deps_errors = found;
        }
    }
    if session.unlisted > 1 {
        return Err(NeedsGo::UnlistedTwice);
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
        modules: session.mains.modules,
        required,
        warnings: [session.warnings, roots.warnings].concat(),
    })
}

/// Where the second walk starts.
struct Start {
    /// What the patterns of the command line name. Go files there are
    /// no patterns.
    matches: Vec<Matched>,
    /// What the first walk found, or `None` without modules.
    graph: Option<Graph>,
}

impl Start {
    /// Finds what the command line of `session` names, and with
    /// modules walks the imports from there for the first time.
    fn find<F: Files>(session: &mut Session<'_, F>) -> Step<Self> {
        let (mut matches, mut graph) = (Vec::new(), None);
        if matches!(session.asked, Asked::Files(_)) {
            graph = first_walk(session)?;
        } else if session.mains.is_empty() {
            matches = gopathmatch::matches(session)?;
        } else {
            matches = roots::matches(session)?;
            let packages = matches.iter().flat_map(|matched| &matched.packages);
            let asked: Vec<Box<str>> = packages.cloned().collect();
            graph = Some(resolve(session, &asked, session.request.tests)?);
        }
        Ok(Self { matches, graph })
    }
}

/// What `go list` does once the packages are loaded: the build that
/// `-compiled` asks for, as far as it goes without a tool, and the
/// imports that only the compiler needs. `order` has every package
/// after the ones it imports.
fn build<F: Files>(
    session: &mut Session<'_, F>,
    packages: &mut [Loading],
    errors: &mut Vec<PackageError>,
    order: &[PackageId],
) -> Step<()> {
    one_copy_without_go_files(packages, order)?;
    no_copy_of_a_cycle(packages, errors, order)?;
    let is_built = built(packages, errors, order);
    let mut failed = vec![true; packages.len()];
    for id in order {
        let deps = deps_of(packages, *id).to_vec();
        let Some(package) = packages.get_mut(id.0) else {
            continue;
        };
        // The build comes to a package that has Go files or that one
        // with Go files imports. It does not start when the package has
        // an error or one that it needs failed.
        let needs_failed = deps.iter().any(|dep| is_set(&failed, *dep));
        let is_asked = has_go_files(package) || is_set(&is_built, *id);
        let is_started = is_asked && !needs_failed && package.public.error.is_none();
        let said = if is_started {
            // It checks the `//go:debug` lines, then runs its tools, then
            // looks for Go files, and it does not look for a package
            // that says it is binary-only.
            let said = build_error(session, package)?;
            if said.is_none() {
                needs_tools(package)?;
            }
            let finds_nothing = package.build != Build::BinaryOnly && !has_go_files(package);
            said.or_else(|| finds_nothing.then(|| no_go_text(&package.public)))
        } else {
            None
        };
        if let Some(said) = said {
            errors.push(PackageError {
                err: said.into(),
                ..PackageError::default()
            });
            package.public.error = Some(ErrorId(errors.len().saturating_sub(1)));
        }
        let has_failed = package.public.error.is_some() || needs_failed;
        if let Some(slot) = failed.get_mut(id.0) {
            *slot = has_failed;
        }
        package.public.compiled = compiled(package, has_failed);
        let compiled = package.compiled_imports.iter().cloned();
        package.public.imports.extend(compiled);
    }
    Ok(())
}

/// Go's names for the packages that are built for a test, which it
/// gives them once the build is done: the import path with the test in
/// brackets, in the package and in the imports of those that import it.
fn name_for_tests(packages: &mut [Loading], order: &[PackageId]) {
    for id in order {
        let deps = deps_of(packages, *id).iter();
        let renamed: Vec<Mapped> = deps
            .filter_map(|dep| packages.get(dep.0))
            .filter_map(|dep| {
                Some(Mapped {
                    written: dep.public.import_path.clone(),
                    resolved: dep.public.described()?.into(),
                })
            })
            .collect();
        let Some(package) = packages.get_mut(id.0) else {
            continue;
        };
        for import in &mut package.public.imports {
            if let Some(new) = renamed.iter().rev().find(|new| new.written == *import) {
                import.clone_from(&new.resolved);
            }
        }
    }
    for id in order {
        if let Some(package) = packages.get_mut(id.0)
            && let Some(new) = package.public.described()
        {
            package.public.import_path = new.into();
        }
    }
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

    /// Adds the packages that test each package of the command line
    /// with test files, after all of those: what `-test` asks for.
    fn add_tests<F: Files>(&mut self, loader: &mut Loader<'_, '_, F>) -> Step<()> {
        let mut sets = Vec::new();
        for id in &self.ids {
            let package = &loader.package(*id)?.public;
            let lists = [List::TestGo, List::XTestGo];
            if lists
                .iter()
                .any(|list| package.listed(*list).next().is_some())
            {
                sets.push(add_tests(loader, *id)?);
            }
        }
        for id in sets.iter().flat_map(TestSet::added) {
            self.add(id);
        }
        Ok(())
    }

    /// Loads the packages of one pattern, and adds the package that
    /// `go list` makes up for a pattern with an error.
    fn load<F: Files>(&mut self, loader: &mut Loader<'_, '_, F>, matched: &Matched) -> Step<()> {
        for path in &matched.packages {
            let id = load_import(loader, &Import::root(path))?.id;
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

/// Refuses two copies of one package for tests where neither has a Go
/// file. The `go` command builds both under one name in its build
/// cache: the first is reported as having no Go files, and the second
/// is taken from what the first left there, without an error. Which is
/// first is up to the order of its build, which is not known here.
fn one_copy_without_go_files(packages: &[Loading], order: &[PackageId]) -> Step<()> {
    let mut seen = BTreeSet::new();
    let copies = order.iter().filter_map(|id| packages.get(id.0));
    for copy in copies.filter(|copy| !copy.public.for_test.is_empty() && !has_go_files(copy)) {
        if !seen.insert(&*copy.public.import_path) {
            return Err(NeedsGo::TestCopies(copy.public.import_path.clone()));
        }
    }
    Ok(())
}

/// Refuses a package whose build runs a tool that is not run here.
fn needs_tools(package: &Loading) -> Step<()> {
    if package.build == Build::Lists && package.public.uses_swig() {
        return Err(NeedsGo::Swig(package.public.import_path.clone()));
    }
    Ok(())
}

/// Whether `package` has a Go file for the compiler.
fn has_go_files(package: &Loading) -> bool {
    package.public.listed(List::Go).next().is_some() || package.public.uses_cgo()
}

/// The packages that the build of `go list -compiled` looks at beyond
/// the ones with Go files: whatever one of those imports. The build
/// does not look at the imports of a package in an import cycle.
fn built(packages: &[Loading], errors: &[PackageError], order: &[PackageId]) -> Vec<bool> {
    let mut is_built = Vec::new();
    for id in order {
        let package = packages.get(id.0);
        if package.is_some_and(|package| has_go_files(package) && !is_cyclic(package, errors)) {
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
    let is_listed = has_go_files(package) && !package.public.is_test_main();
    if has_failed || is_known || package.build == Build::BinaryOnly || !is_listed {
        Compiled::Nothing
    } else if package.public.uses_cgo() || package.public.uses_swig() {
        Compiled::Cgo
    } else {
        Compiled::GoFiles
    }
}

/// The imports of `package` that stand for a package of another path.
fn import_map(package: &Loading) -> Vec<Mapped> {
    let written = package.raw_imports.iter().chain(&package.compiled_imports);
    // Go keeps them in a map, so of two for one path the later stays.
    let map: BTreeMap<&Box<str>, &Box<str>> = written
        .zip(&package.public.imports)
        .filter(|(written, resolved)| written != resolved)
        .collect();
    let mapped = map.into_iter().map(|(written, resolved)| Mapped {
        written: written.clone(),
        resolved: resolved.clone(),
    });
    mapped.collect()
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
