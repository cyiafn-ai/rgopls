//! Reading the directory of a package in the second walk: Go's
//! `loadPackageData` and `copyBuild`.

use gobuild::{DebugLine, Declared, Part};
use gosyntax::literal::quote;

use super::fault::DataFault;
use super::files::Files;
use super::gopathmode::Expected;
use super::loader::{Import, Loader};
use super::modules::Trouble;
use super::needs::Step;
use super::package::{Build, PackageId};
use super::paths::is_standard_import_path;
use super::resolve::{Lookup, Refusal};

/// The fault of a package whose path the module loader found no
/// directory for and said nothing about.
fn unresolved(path: &str) -> DataFault {
    let path = quote(path);
    DataFault::Other(
        format!("unknown import path {path}: internal error: module loader did not resolve import")
            .into(),
    )
}

/// Gives the package `id` the error of a directory `dir` that is not
/// there.
fn absent<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
    dir: Box<str>,
) -> Step<()> {
    let text = format!("cannot find package \".\" in:\n\t{dir}");
    if loader.graph.is_none() {
        // Without modules a package is named by a directory that may
        // not be there, and keeps it.
        loader.package(id)?.public.dir = dir;
    }
    loader.set_data_error(id, import, DataFault::Other(text.into()))
}

/// Reads the directory that `lookup` found for the package `id`:
/// Go's `loadPackageData` and `copyBuild`. It gives the package as
/// `gobuild` read it, for the places of its imports.
pub fn read<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
    lookup: Lookup,
) -> Step<Option<gobuild::Package>> {
    let Lookup { path, found } = lookup;
    let refusal = found.refusal.map(|refusal| match refusal {
        Refusal::NoGo => None,
        Refusal::Text(text) => Some(DataFault::Other(text)),
        Refusal::Sums => {
            loader.session.modules.owe(Trouble::Sum);
            None
        }
        Refusal::Unreachable => {
            loader.session.modules.owe(Trouble::Unreachable);
            None
        }
    });
    let Some(dir) = found.dir else {
        let fault = refusal.flatten().unwrap_or_else(|| unresolved(&path));
        loader.set_data_error(id, import, fault)?;
        return Ok(None);
    };
    let Some(mut built) = loader.import(id, &dir)? else {
        absent(loader, id, import, dir)?;
        return Ok(None);
    };
    let standard = loader.session.is_in_goroot(&dir) && is_standard_import_path(&path);
    let expected = Expected::of(&built, import.path);
    let fault = built
        .fault
        .take()
        .map(DataFault::from)
        .or_else(|| refusal.flatten())
        .or_else(|| expected.as_ref()?.fault(&dir));
    let package = loader.package(id)?;
    package.public.dir = dir;
    package.public.name.clone_from(&built.name);
    package.public.files.clone_from(&built.files);
    package.standard = standard;
    package.expected = expected;
    package.build = if built.binary_only {
        Build::BinaryOnly
    } else {
        Build::Lists
    };
    package.debug_lines = debug_lines(&built, Part::Package);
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

/// The `//go:debug` lines of one part of the package `built`.
pub fn debug_lines(built: &gobuild::Package, part: Part) -> Vec<DebugLine> {
    let of_part = built.debug_lines.iter().filter(|line| line.part == part);
    of_part.cloned().collect()
}
