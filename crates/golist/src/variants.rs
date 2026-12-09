//! The packages that `-test` adds for a package of the command line:
//! Go's `TestPackagesAndErrors`. They are the package with its test
//! files, the package of its external tests and the program that runs
//! both.

use gobuild::{Declared, List, Listed, Part, Position, SyntaxError};
use gopath::join;

use super::checks::{SIMD_BRIDGE, has_simd};
use super::embed::{Embedded, resolve_embed};
use super::files::Files;
use super::linking::linker_deps;
use super::load::load_import;
use super::loader::{Import, Loader, Place};
use super::needs::{NeedsGo, Step};
use super::package::{Build, ErrorId, Loading, Package, PackageError, PackageId, TESTMAIN};
use super::recompile::{TestSet, recompile};
use super::testfuncs::{TestFault, TestFuncs};

/// What the program that runs tests imports whatever the tests are:
/// Go's `TestMainDeps`.
const TEST_MAIN_DEPS: [&str; 4] = ["os", "reflect", "testing", "testing/internal/testdeps"];

/// What following the imports and embed patterns of the test files of
/// one part of a package gave.
#[derive(Default)]
struct Followed {
    /// The imports as the files have them.
    raw: Vec<Box<str>>,
    /// The import paths of the packages they name.
    resolved: Vec<Box<str>>,
    /// The packages they name and the one the compiler adds, without
    /// the tested package itself.
    deps: Vec<PackageId>,
    /// Whether an import names the tested package.
    imports_tested: bool,
    /// The package that the compiler adds: the bridge of `simd`.
    compiled: Vec<Box<str>>,
    /// The files that the embed patterns match.
    embed_files: Vec<Box<str>>,
    /// The first error among them, which is the error of the package
    /// that the files make.
    error: Option<ErrorId>,
}

/// The files of `package` on `list`, as the Go files of another package.
fn as_go_files(package: &Package, list: List) -> Vec<Listed> {
    let named = package.listed(list).map(|name| Listed {
        list: List::Go,
        name: name.into(),
    });
    named.collect()
}

/// Follows the imports of the test files of `part` of the package
/// `tested`, and resolves their embed patterns, as Go does it under the
/// name for them that the caller put on the stack of imports. `built`
/// is the package as `gobuild` read it.
fn follow<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    tested: PackageId,
    built: &gobuild::Package,
    part: Part,
) -> Step<Followed> {
    let tested_path = loader.package(tested)?.public.import_path.clone();
    let mut followed = Followed::default();
    for declaration in built.declared(Declared::Import, part) {
        let path = &*declaration.text;
        let pos = Some(Place {
            built,
            declared: Declared::Import,
            part,
            text: path,
        });
        let import = Import {
            path,
            parent: Some(tested),
            pos,
            allows_bridge: false,
        };
        let reached = load_import(loader, &import)?;
        followed.error = followed.error.or(reached.refusal);
        let resolved = loader.package(reached.id)?.public.import_path.clone();
        if part == Part::XTest && resolved == tested_path {
            followed.imports_tested = true;
        } else {
            followed.deps.push(reached.id);
        }
        followed.raw.push(path.into());
        followed.resolved.push(resolved);
    }
    // Go names the packages in the place of the paths that the files
    // have. The two differ for a path that names a directory.
    let public = &mut loader.package(tested)?.public;
    let written = match part {
        Part::XTest => &mut public.xtest_imports,
        Part::Test | Part::Package => &mut public.test_imports,
    };
    written.clone_from(&followed.resolved);
    if has_simd(loader.session.request.context, &followed.resolved) {
        let import = Import {
            path: SIMD_BRIDGE,
            parent: Some(tested),
            pos: None,
            allows_bridge: true,
        };
        let reached = load_import(loader, &import)?;
        followed.error = followed.error.or(reached.refusal);
        followed.deps.push(reached.id);
        let resolved = loader.package(reached.id)?.public.import_path.clone();
        followed.compiled.push(resolved);
    }
    embed(loader, built, part, &mut followed)?;
    Ok(followed)
}

/// Resolves the embed patterns of the test files of `part`. A pattern
/// that cannot be resolved is the error of the package with the test
/// files whatever its imports are, and that of the external tests only
/// where no import is refused.
fn embed<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    built: &gobuild::Package,
    part: Part,
    followed: &mut Followed,
) -> Step<()> {
    let patterns: Vec<&str> = built
        .declared(Declared::Embed, part)
        .map(|pattern| &*pattern.text)
        .collect();
    match resolve_embed(&mut loader.session.tree, &built.dir, &patterns)? {
        Embedded::Files(files) => followed.embed_files = files,
        Embedded::Fault { .. } if part == Part::XTest && followed.error.is_some() => {}
        Embedded::Fault { pattern, text } => {
            let error = loader.add_error(format!("pattern {pattern}: {text}"));
            let pos = Place {
                built,
                declared: Declared::Embed,
                part,
                text: &pattern,
            };
            loader.set_pos(error, Some(pos))?;
            followed.error = Some(error);
        }
    }
    Ok(())
}

/// The package `tested` with its test files, `p [p.test]`, or the
/// package itself where it has no test files and is no program.
fn with_tests<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    tested: PackageId,
    built: &gobuild::Package,
    followed: Followed,
) -> Step<PackageId> {
    let package = loader.package(tested)?;
    let tests = as_go_files(&package.public, List::TestGo);
    if tests.is_empty() && *package.public.name != *"main" {
        return Ok(tested);
    }
    let mut copy = package.clone();
    let public = &mut copy.public;
    public.error = public.error.or(followed.error);
    public.for_test.clone_from(&public.import_path);
    public.files.extend(tests);
    public.imports.splice(0..0, followed.resolved);
    public.embed_files.extend(followed.embed_files);
    copy.raw_imports.splice(0..0, followed.raw);
    for path in followed.compiled {
        if !copy.compiled_imports.contains(&path) {
            copy.compiled_imports.push(path);
        }
    }
    let mut deps = followed.deps;
    deps.extend(copy.deps.take().unwrap_or_default());
    copy.deps = Some(deps);
    if built.go_debug.contains(&Part::Test) && copy.build == Build::Lists {
        copy.build = Build::ChecksGoDebug;
    }
    Ok(loader.keep(copy))
}

/// The package of the external tests of `set.tested`,
/// `p_test [p.test]`, where there are such tests.
fn external<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    set: &TestSet,
    built: &gobuild::Package,
    followed: Followed,
) -> Step<Option<PackageId>> {
    let package = &loader.package(set.tested)?.public;
    let files = as_go_files(package, List::XTestGo);
    if files.is_empty() {
        return Ok(None);
    }
    let mut deps = followed.deps;
    if followed.imports_tested {
        deps.push(set.with_tests);
    }
    let is_checked = built.go_debug.contains(&Part::XTest);
    let made = Loading {
        public: Package {
            dir: package.dir.clone(),
            import_path: format!("{}_test", package.import_path).into(),
            name: format!("{}_test", package.name).into(),
            for_test: package.import_path.clone(),
            module: package.module,
            files,
            embed_files: followed.embed_files,
            imports: followed.resolved,
            error: followed.error,
            ..Package::default()
        },
        build: if is_checked {
            Build::ChecksGoDebug
        } else {
            Build::Lists
        },
        raw_imports: followed.raw,
        compiled_imports: followed.compiled,
        deps: Some(deps),
        ..Loading::default()
    };
    Ok(Some(loader.keep(made)))
}

/// The program that runs the tests of `tested`, `p.test`, with what
/// every such program imports.
fn test_main<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    tested: PackageId,
    with_tests: PackageId,
) -> Step<PackageId> {
    let context = loader.session.request.context;
    let package = &loader.package(tested)?.public;
    let mut public = Package {
        dir: package.dir.clone(),
        import_path: format!("{}.test", package.import_path).into(),
        name: "main".into(),
        module: package.module,
        files: vec![Listed {
            list: List::Go,
            name: TESTMAIN.into(),
        }],
        imports: TEST_MAIN_DEPS.map(Box::from).to_vec(),
        ..Package::default()
    };
    let inner_path = loader.package(with_tests)?.public.import_path.clone();
    let linked = linker_deps(context).unwrap_or_else(|text| {
        public.error = Some(loader.keep_error(PackageError {
            err: text.into(),
            ..PackageError::default()
        }));
        Vec::new()
    });
    let mut deps = Vec::new();
    loader.stack.push("testmain".into());
    for dep in TEST_MAIN_DEPS.into_iter().chain(linked) {
        deps.push(if *dep == *inner_path {
            with_tests
        } else {
            load_import(loader, &Import::root(dep))?.id
        });
    }
    loader.stack.pop();
    let made = Loading {
        public,
        deps: Some(deps),
        ..Loading::default()
    };
    Ok(loader.keep(made))
}

/// Go's `loadTestFuncs` for the package `tested`: reads its test files
/// whole and gives the program `main` the first error in them, unless it
/// has one.
fn check_funcs<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    tested: PackageId,
    main: PackageId,
    built: &gobuild::Package,
) -> Step<()> {
    let package = &loader.package(tested)?.public;
    let tested_path = package.import_path.clone();
    let lists = [List::TestGo, List::XTestGo];
    let names = lists.into_iter().flat_map(|list| package.listed(list));
    let names: Vec<Box<str>> = names.map(Box::from).collect();
    let mut funcs = TestFuncs::default();
    let mut found = None;
    for name in names {
        let source = loader.session.tree.read(&join(&built.dir, &name))?;
        if let Err(fault) = funcs.load(&source) {
            found = Some((name, fault));
            break;
        }
    }
    let Some((name, fault)) = found else {
        return Ok(());
    };
    if loader.package(main)?.public.error.is_some() {
        return Ok(());
    }
    let error = match fault {
        TestFault::Syntax(errors) => {
            let placed = errors.into_iter().map(|error| SyntaxError {
                at: built.position_in(&name, &error.place),
                message: error.text,
            });
            let first = placed.min_by(|one, other| one.sort_key().cmp(&other.sort_key()));
            let SyntaxError { at, message } = first.ok_or(NeedsGo::Internal)?;
            let short = Position {
                file: loader.session.short_path(&at.file)?.into(),
                ..at
            };
            PackageError {
                import_stack: vec![tested_path],
                pos: short.to_string().into(),
                err: message,
                ..PackageError::default()
            }
        }
        TestFault::Signature(at, text) => PackageError {
            err: format!("{}: {text}", built.position_in(&name, &at)).into(),
            ..PackageError::default()
        },
        TestFault::TwoMains => PackageError {
            err: "multiple definitions of TestMain".into(),
            ..PackageError::default()
        },
    };
    let id = loader.keep_error(error);
    loader.package(main)?.public.error = Some(id);
    Ok(())
}

/// Makes the program `set.main` import the packages with the tests, as
/// Go does once it has read the test files.
fn import_tests<F: Files>(loader: &mut Loader<'_, '_, F>, set: &TestSet) -> Step<()> {
    let inner = &loader.package(set.with_tests)?.public;
    let has_go_files = inner.listed(List::Go).next().is_some() || inner.uses_cgo();
    let mut added = Vec::new();
    if has_go_files {
        added.push((set.with_tests, inner.import_path.clone()));
    }
    if let Some(external) = set.external {
        let path = loader.package(external)?.public.import_path.clone();
        added.push((external, path));
    }
    let main = loader.package(set.main)?;
    let mut deps = main.deps.take().unwrap_or_default();
    for (id, path) in added {
        deps.push(id);
        main.public.imports.push(path);
    }
    main.deps = Some(deps);
    main.public.imports.sort();
    main.public.imports.dedup();
    main.raw_imports.clone_from(&main.public.imports);
    Ok(())
}

/// Go's `TestPackagesAndErrors`: the packages that test the package
/// `tested`, which has test files.
pub fn add_tests<F: Files>(loader: &mut Loader<'_, '_, F>, tested: PackageId) -> Step<TestSet> {
    let package = &loader.package(tested)?.public;
    let (dir, path) = (package.dir.clone(), package.import_path.clone());
    let built = loader.session.import(&dir, None)?;
    let built = built.ok_or(NeedsGo::Internal)?;
    loader.stack.push(format!("{path} (test)").into());
    let inner = follow(loader, tested, &built, Part::Test)?;
    loader.stack.pop();
    loader.stack.push(format!("{path}_test").into());
    let outer = follow(loader, tested, &built, Part::XTest)?;
    loader.stack.pop();
    let with_tests = with_tests(loader, tested, &built, inner)?;
    let mut set = TestSet {
        tested,
        main: tested,
        with_tests,
        external: None,
    };
    set.external = external(loader, &set, &built, outer)?;
    set.main = test_main(loader, tested, with_tests)?;
    check_funcs(loader, tested, set.main, &built)?;
    import_tests(loader, &set)?;
    if let Some(cycle) = recompile(&mut loader.packages, &set) {
        let error = loader.keep_error(cycle);
        loader.package(set.with_tests)?.public.error = Some(error);
    }
    Ok(set)
}
