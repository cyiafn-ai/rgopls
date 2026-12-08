//! The second walk over the imports: Go's `load.PackagesAndErrors`,
//! which reads every package and finds what is wrong with it.

use std::collections::BTreeSet;
use std::mem::take;

use gobuild::{Declared, Part};
use gosyntax::literal::quote;

use super::checks::{compiled_imports, drop_c_files, moved_command, stray_c_files, unsafe_name};
use super::embed::{Embedded, resolve_embed};
use super::fault::{DataFault, refused_path};
use super::files::Files;
use super::linking::linker_deps;
use super::loader::{Import, Loader, Place};
use super::modpath::{is_safe_arg, to_fold};
use super::needs::Step;
use super::package::{Build, ErrorId, PackageId};
use super::paths::{is_local_import, is_standard_import_path};
use super::resolve::{Lookup, Refusal, lookup};
use super::visible::refuse_importer;

/// Import paths.
type Paths = Vec<Box<str>>;

/// Adds `path` to `paths` unless it is there, and says whether it did.
fn push_new(paths: &mut Paths, path: &str) -> bool {
    let is_new = !paths.iter().any(|known| **known == *path);
    if is_new {
        paths.push(path.into());
    }
    is_new
}

/// A package whose imports are being followed.
struct Frame {
    /// The package.
    id: PackageId,
    /// The package as `gobuild` read it, for the places of its imports.
    built: Option<Box<gobuild::Package>>,
    /// The imports to follow.
    paths: Paths,
    /// How many of them were taken up.
    taken: usize,
    /// The packages of the imports that were followed.
    deps: Vec<PackageId>,
}

impl Frame {
    /// Takes up the next import that names a package, and says whether
    /// there was one. `C` names none.
    fn take(&mut self) -> bool {
        while let Some(path) = self.paths.get(self.taken) {
            self.taken += 1;
            if **path != *"C" {
                return true;
            }
        }
        false
    }

    /// The import that was taken up last.
    fn import(&self) -> Import<'_> {
        let last = self.paths.get(self.taken.saturating_sub(1));
        let path = last.map_or("", |path| &**path);
        let pos = self.built.as_ref().map(|built| Place {
            built,
            declared: Declared::Import,
            text: path,
        });
        Import {
            path,
            parent: Some(self.id),
            pos,
        }
    }
}

/// The package that an import led to.
#[derive(Clone, Copy)]
struct Arrival {
    /// The package.
    id: PackageId,
    /// Whether Go checks who imports it. It does not for a path that it
    /// refuses at sight.
    is_checked: bool,
}

/// What taking up an import gives.
enum Entered {
    /// The package is there, with everything it imports.
    Arrived(Arrival),
    /// The package is new, and these are its imports to follow.
    Open(Frame),
}

/// Go's `loadImport` for a package of the command line: loads the
/// package `path` and everything it imports. Go calls itself for every
/// import. Here the packages on the way down are a list, so that imports
/// nested deep need no deep stack.
pub fn load_root<F: Files>(loader: &mut Loader<'_, '_, F>, path: &str) -> Step<PackageId> {
    let root = Import {
        path,
        parent: None,
        pos: None,
    };
    let mut above: Vec<Frame> = Vec::new();
    let mut entered = enter(loader, &root)?;
    loop {
        let arrived = descend(loader, &root, &mut above, entered)?;
        let import = above.last().map_or(root, Frame::import);
        let refusal = if arrived.is_checked {
            refuse_import(loader, arrived.id, &import)?
        } else {
            None
        };
        let Some(mut importer) = above.pop() else {
            return Ok(arrived.id);
        };
        note(loader, &mut importer, arrived.id, refusal)?;
        entered = Entered::Open(importer);
    }
}

/// Follows imports down from `entered`, the first of each package
/// first, to the first package that is loaded with everything it
/// imports. `above` holds the packages on the way, the importer of that
/// package last.
fn descend<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    root: &Import<'_>,
    above: &mut Vec<Frame>,
    mut entered: Entered,
) -> Step<Arrival> {
    loop {
        let mut frame = match entered {
            Entered::Arrived(arrived) => return Ok(arrived),
            Entered::Open(frame) => frame,
        };
        if !frame.take() {
            let import = above.last().map_or(*root, Frame::import);
            return leave(loader, frame, &import);
        }
        entered = enter(loader, &frame.import())?;
        above.push(frame);
    }
}

/// The start of Go's `loadImport`: finds the package of an import, and
/// reads it if it is new.
fn enter<F: Files>(loader: &mut Loader<'_, '_, F>, import: &Import<'_>) -> Step<Entered> {
    let path = import.path;
    if let Some(fault) = refused_path(path) {
        let id = loader.add(path, Box::default());
        let unplaced = Import {
            pos: None,
            ..*import
        };
        loader.stack.push(path.into());
        loader.set_data_error(id, &unplaced, fault)?;
        loader.stack.pop();
        let is_checked = false;
        return Ok(Entered::Arrived(Arrival { id, is_checked }));
    }
    let parent = import
        .parent
        .and_then(|parent| loader.packages.get(parent.0));
    let standard_parent = parent
        .filter(|parent| parent.standard)
        .map(|parent| parent.public.import_path.clone());
    let found = lookup(
        loader.session,
        loader.graph,
        standard_parent.as_deref(),
        path,
    )?;
    let is_checked = true;
    if let Some(id) = loader.by_path.get(&found.path).copied() {
        loader.stack.push(path.into());
        loader.reuse(id)?;
        loader.stack.pop();
        return Ok(Entered::Arrived(Arrival { id, is_checked }));
    }
    let id = loader.add(&found.path, Box::default());
    loader.package(id)?.local = is_local_import(path);
    loader.by_path.insert(found.path.clone(), id);
    let opened = open(loader, id, import, found)?;
    let arrived = Entered::Arrived(Arrival { id, is_checked });
    Ok(opened.map_or(arrived, Entered::Open))
}

/// What Go's `load` does with the package `dep` of the import that
/// `importer` took up last, and with the error that the import is.
fn note<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    importer: &mut Frame,
    dep: PackageId,
    refusal: Option<ErrorId>,
) -> Step<()> {
    let resolved = loader
        .packages
        .get(dep.0)
        .map(|dep| dep.public.import_path.clone());
    let package = loader.package(importer.id)?;
    if package.public.error.is_none() {
        package.public.error = refusal;
    }
    let index = importer.taken.saturating_sub(1);
    if let (Some(slot), Some(resolved)) = (package.public.imports.get_mut(index), resolved) {
        *slot = resolved;
    }
    importer.deps.push(dep);
    Ok(())
}

/// The end of Go's `load`, once the imports of a package are followed.
/// `import` is the import that led to the package.
fn leave<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    frame: Frame,
    import: &Import<'_>,
) -> Step<Arrival> {
    let id = frame.id;
    loader.package(id)?.deps = Some(frame.deps);
    check_c_files(loader, id, import)?;
    loader.stack.pop();
    let is_checked = true;
    Ok(Arrival { id, is_checked })
}

/// The checks of `loadImport` on who may import the package `id`.
fn refuse_import<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
) -> Step<Option<ErrorId>> {
    let Some(parent) = import
        .parent
        .and_then(|parent| loader.packages.get(parent.0))
    else {
        return Ok(None);
    };
    let Some(package) = loader.packages.get(id.0) else {
        return Ok(None);
    };
    let context = loader.session.request.context;
    let refusal = refuse_importer(context, parent, package, import.path);
    let Some(text) = refusal else {
        return Ok(None);
    };
    let error = loader.add_error(text);
    loader.set_pos(error, import.pos)?;
    Ok(Some(error))
}

/// Reads the directory that `lookup` found for the package `id`:
/// Go's `loadPackageData` and `copyBuild`. It gives the package as
/// `gobuild` read it, for the places of its imports.
fn read<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
    lookup: Lookup,
) -> Step<Option<gobuild::Package>> {
    let Lookup { path, found } = lookup;
    let refusal = found.refusal.map(|refusal| match refusal {
        Refusal::NoGo => None,
        Refusal::Text(text) => Some(DataFault::Other(text)),
    });
    let Some(dir) = found.dir else {
        let fault = refusal.flatten().unwrap_or_else(|| {
            DataFault::Other(
                format!(
                    "unknown import path {}: internal error: module loader did not resolve import",
                    quote(&path)
                )
                .into(),
            )
        });
        loader.set_data_error(id, import, fault)?;
        return Ok(None);
    };
    let Some(mut built) = loader.session.import(&dir, None)? else {
        let text = format!("cannot find package \".\" in:\n\t{dir}");
        loader.set_data_error(id, import, DataFault::Other(text.into()))?;
        return Ok(None);
    };
    let standard = loader.session.is_in_goroot(&dir) && is_standard_import_path(&path);
    let fault = built
        .fault
        .take()
        .map(DataFault::from)
        .or_else(|| refusal.flatten());
    let package = loader.package(id)?;
    package.public.dir = dir;
    package.public.name.clone_from(&built.name);
    package.public.files.clone_from(&built.files);
    package.standard = standard;
    package.build = match (built.binary_only, built.go_debug) {
        (true, _) => Build::BinaryOnly,
        (false, true) => Build::ChecksGoDebug,
        (false, false) => Build::Lists,
    };
    let texts = |part| -> Vec<Box<str>> {
        let declared = built.declared(Declared::Import, part);
        declared
            .map(|declaration| declaration.text.clone())
            .collect()
    };
    package.public.imports = texts(Part::Package);
    package.raw_imports = texts(Part::Package);
    package.public.test_imports = texts(Part::Test);
    package.public.xtest_imports = texts(Part::XTest);
    if let Some(fault) = fault {
        loader.set_data_error(id, import, fault)?;
    }
    Ok(Some(built))
}

/// The checks of `load` on the import path, before the imports are
/// followed. It says whether the loading goes on.
fn check_path<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
) -> Step<bool> {
    let path = loader.package(id)?.public.import_path.clone();
    let fold = to_fold(&path);
    let other = loader
        .folds
        .entry(fold)
        .or_insert_with(|| path.clone())
        .clone();
    let text = if other != path {
        format!(
            "case-insensitive import collision: {} and {}",
            quote(&path),
            quote(&other)
        )
    } else if is_safe_arg(&path) {
        return Ok(true);
    } else {
        format!("invalid import path {}", quote(&path))
    };
    loader.set_error(id, import, text)?;
    Ok(false)
}

/// Go's `load` up to the imports: fills in the new package `id` from
/// the directory that `found` names. It gives the imports to follow, or
/// `None` where an error ends the loading.
fn open<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
    found: Lookup,
) -> Step<Option<Frame>> {
    let built = read(loader, id, import, found)?;
    let Some(paths) = import_paths(loader, id, import)? else {
        return Ok(None);
    };
    if !check_path(loader, id, import)? {
        return Ok(None);
    }
    // Go names the module of a package only once its path has
    // passed these checks.
    let graph = loader.graph;
    let package = loader.package(id)?;
    package.public.in_main_module =
        !package.public.dir.is_empty() && graph.is_main(&package.public.import_path);
    // From here to `leave` the package is on the stack of imports.
    loader.stack.push(import.path.into());
    if let Some(built) = &built {
        embed(loader, id, import, built)?;
    }
    if let Some(text) = unsafe_name(&loader.package(id)?.public) {
        loader.set_error(id, import, text)?;
        loader.stack.pop();
        return Ok(None);
    }
    Ok(Some(Frame {
        id,
        built: built.map(Box::new),
        deps: Vec::with_capacity(paths.len()),
        paths,
        taken: 0,
    }))
}

/// Resolves the embed patterns of the package `id`.
fn embed<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
    built: &gobuild::Package,
) -> Step<()> {
    let dir = loader.package(id)?.public.dir.clone();
    let patterns: Vec<&gobuild::Declaration> =
        built.declared(Declared::Embed, Part::Package).collect();
    let texts: Vec<&str> = patterns.iter().map(|pattern| &*pattern.text).collect();
    match resolve_embed(&mut loader.session.tree, &dir, &texts)? {
        Embedded::Files(files) => loader.package(id)?.public.embed_files = files,
        Embedded::Fault { pattern, text } => {
            loader.set_error(id, import, format!("pattern {pattern}: {text}"))?;
            let pos = Place {
                built,
                declared: Declared::Embed,
                text: &pattern,
            };
            if let Some(error) = loader.package(id)?.public.error {
                loader.set_pos(error, Some(pos))?;
            }
        }
    }
    Ok(())
}

/// The imports of the package `id` with those that Go adds for `cgo`
/// and the linker, or `None` where the package has an error that
/// ends its loading.
fn import_paths<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
) -> Step<Option<Paths>> {
    let context = loader.session.request.context;
    let package = loader.package(id)?;
    if let Some(text) = moved_command(&package.public) {
        loader.set_error(id, import, text)?;
        return Ok(None);
    }
    let mut paths = package.public.imports.clone();
    for added in compiled_imports(context, package) {
        if push_new(&mut paths, added) {
            package.compiled_imports.push(added.into());
        }
    }
    if *package.public.name != *"main" {
        return Ok(Some(paths));
    }
    let deps = match linker_deps(context) {
        Ok(deps) => deps,
        Err(text) => {
            loader.set_error(id, import, text)?;
            return Ok(None);
        }
    };
    for dep in deps {
        push_new(&mut paths, dep);
    }
    Ok(Some(paths))
}

/// The end of `load`: without cgo the C files are not listed, and
/// with it they need a file that imports `C`.
fn check_c_files<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
) -> Step<()> {
    let cgo_enabled = loader.session.request.context.cgo_enabled;
    let package = loader.package(id)?;
    if !cgo_enabled {
        drop_c_files(&mut package.public);
    }
    let stray = stray_c_files(&package.public);
    stray.map_or(Ok(()), |text| loader.set_error(id, import, text))
}

/// Go's `Resolve`: the imports of the tests of the package `id` as
/// the paths of the packages they name, sorted and each once.
pub fn resolve_tests<F: Files>(loader: &mut Loader<'_, '_, F>, id: PackageId) -> Step<()> {
    let package = loader.package(id)?;
    let parent = package.standard.then(|| package.public.import_path.clone());
    let tests = take(&mut package.public.test_imports);
    let xtests = take(&mut package.public.xtest_imports);
    let tests = resolve_paths(loader, parent.as_deref(), tests)?;
    let xtests = resolve_paths(loader, parent.as_deref(), xtests)?;
    let package = loader.package(id)?;
    package.public.test_imports = tests;
    package.public.xtest_imports = xtests;
    Ok(())
}

/// The packages that the imports `written` of a package of the
/// standard library `parent`, or of any other package, name.
fn resolve_paths<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    parent: Option<&str>,
    written: Paths,
) -> Step<Paths> {
    let mut paths = BTreeSet::new();
    for path in written {
        let found = lookup(loader.session, loader.graph, parent, &path)?;
        let is_refused = found.found.refusal.is_some();
        paths.insert(if is_refused { path } else { found.path });
    }
    Ok(paths.into_iter().collect())
}
