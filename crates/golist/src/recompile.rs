//! The packages that are built a second time for a test: Go's
//! `recompileForTest`. A package that imports the tested package gets
//! the one with the test files instead, and so does what imports that
//! package, up to the program that runs the tests.

use std::collections::{BTreeSet, HashMap, VecDeque};

use super::needs::{NeedsGo, Step};
use super::order::{deps_of, post_order};
use super::package::{Loading, PackageError, PackageId};

/// What the `go` command says of a package that the copies for its
/// test make import itself.
const IN_TEST: &str = "import cycle not allowed in test";

/// The packages that test one package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestSet {
    /// The package that is tested.
    pub tested: PackageId,
    /// The program that runs the tests: `p.test`.
    pub main: PackageId,
    /// The package with its test files: `p [p.test]`. It is the tested
    /// package itself where that has no test files of its own and is
    /// no program.
    pub with_tests: PackageId,
    /// The package of the external tests: `p_test [p.test]`.
    pub external: Option<PackageId>,
}

impl TestSet {
    /// The packages that the `go` command adds to those of the command
    /// line, in its order.
    pub(crate) fn added(&self) -> impl Iterator<Item = PackageId> {
        let with_tests = (self.with_tests != self.tested).then_some(self.with_tests);
        [Some(self.main), with_tests, self.external]
            .into_iter()
            .flatten()
    }

    /// Whether Go changes the imports of the package `id` where it is,
    /// because the package is built for this test alone.
    fn owns(&self, id: PackageId) -> bool {
        id == self.main || id == self.with_tests || Some(id) == self.external
    }
}

/// What the package `id` imports once every import that has a copy for
/// the test gives way to the copy: the loop over the imports in Go's
/// `recompileForTest`. `own` is the copy that `id` gets with the first
/// import that changes. From that import on it stands for `id`, so a
/// package that imports itself imports its copy only where that import
/// comes later.
fn swap(
    deps: &[PackageId],
    copies: &HashMap<PackageId, PackageId>,
    id: PackageId,
    own: Option<PackageId>,
) -> Vec<PackageId> {
    let mut is_split = false;
    let for_test = |dep: &PackageId| {
        let own = own.filter(|_| is_split && *dep == id);
        let copy = own.or_else(|| copies.get(dep).copied()).unwrap_or(*dep);
        is_split |= copy != *dep;
        copy
    };
    deps.iter().map(for_test).collect()
}

/// Gives every package that the program of `set` needs and that needs
/// the tested package a copy for the test, which imports the package
/// with the test files, and gives the error where that makes the tested
/// package import itself.
pub fn recompile(packages: &mut Vec<Loading>, set: &TestSet) -> Option<PackageError> {
    let tested_path = packages.get(set.tested.0)?.public.import_path.clone();
    let mut copies = HashMap::from([(set.tested, set.with_tests)]);
    for id in post_order(packages, &[set.main]) {
        if id == set.tested {
            continue;
        }
        // Go changes the imports of a package of the test where it is.
        let own = (!set.owns(id)).then_some(PackageId(packages.len()));
        let deps = deps_of(packages, id);
        let swapped = swap(deps, &copies, id, own);
        let package = packages.get(id.0)?;
        // A program that the tests import is built as a library.
        let is_program = *package.public.name == *"main" && id != set.main && id != set.with_tests;
        if swapped == deps && !is_program {
            continue;
        }
        if let Some(copy) = own {
            let mut twin = package.clone();
            twin.public.for_test.clone_from(&tested_path);
            packages.push(twin);
            copies.insert(id, copy);
        }
        packages.get_mut(own.unwrap_or(id).0)?.deps = Some(swapped);
    }
    cycle(packages, set.with_tests)
}

/// Go's search for an import cycle after the copies are made: the
/// shortest way from the package `start` back to it, as an error.
fn cycle(packages: &[Loading], start: PackageId) -> Option<PackageError> {
    let mut importer_of: HashMap<PackageId, Option<PackageId>> = HashMap::new();
    let mut queue = VecDeque::new();
    for dep in deps_of(packages, start) {
        importer_of.insert(*dep, None);
        queue.push_back(*dep);
    }
    while let Some(id) = queue.pop_front() {
        for dep in deps_of(packages, id) {
            if !importer_of.contains_key(dep) {
                importer_of.insert(*dep, Some(id));
                queue.push_back(*dep);
            }
        }
    }
    // The way is found from its end: who imports the package, who
    // imports that one, up to an import of the package itself.
    let mut import_stack = Vec::new();
    let mut at = importer_of.contains_key(&start).then_some(start);
    while let Some(id) = at {
        import_stack.push(packages.get(id.0)?.public.import_path.clone());
        at = importer_of.get(&id).copied().flatten();
    }
    if import_stack.is_empty() {
        return None;
    }
    import_stack.push(packages.get(start.0)?.public.import_path.clone());
    import_stack.reverse();
    Some(PackageError {
        import_stack,
        pos: Box::default(),
        err: IN_TEST.into(),
        is_cycle: true,
    })
}

/// Refuses a listing where a package that its own test makes import
/// itself is built for another test too. Without test files of its
/// own such a package is the one the other test copies, and the `go`
/// command gives it the error of the cycle and copies it at once, in
/// two goroutines. `order` has the packages of the listing.
pub fn no_copy_of_a_cycle(
    packages: &[Loading],
    errors: &[PackageError],
    order: &[PackageId],
) -> Step<()> {
    let listed = || order.iter().filter_map(|id| packages.get(id.0));
    let is_cycle = |package: &&Loading| {
        let error = package.public.error.and_then(|id| errors.get(id.0));
        package.public.for_test.is_empty() && error.is_some_and(|error| *error.err == *IN_TEST)
    };
    let cycles: BTreeSet<&str> = listed()
        .filter(is_cycle)
        .map(|package| &*package.public.import_path)
        .collect();
    let mut copies = listed().filter(|package| !package.public.for_test.is_empty());
    let raced = copies.find(|copy| cycles.contains(&*copy.public.import_path));
    raced.map_or(Ok(()), |copy| {
        Err(NeedsGo::TestCycle(copy.public.import_path.clone()))
    })
}
