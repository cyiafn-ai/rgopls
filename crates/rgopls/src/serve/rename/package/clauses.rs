//! The edits to Go files that a renaming of a package makes: gopls's
//! `updatePackageDeclsAndImports`, `renamePackageClause` and
//! `renameImports`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::sync::Arc;

use gosyntax::ast::ImportSpec;
use gosyntax::literal::{quote, unquote_bytes};
use jsonrpc::ResponseError;

use super::super::super::location::failed;
use super::super::super::lookup;
use super::super::super::packages::between;
use super::super::super::server::Server;
use super::super::super::{dependents, diagnose};
use super::super::written::{Pending, conflicted};
use super::super::{Files, ODD, unchecked};
use super::check::Moving;
use crate::golang::header;
use crate::golang::rename::{self, Imported};
use crate::metadata::{Id, Package};
use crate::typecheck::import::allowed;
use crate::views::in_dir;

/// The bytes from a start to an end of a file's text, and what
/// replaces them.
pub(super) type ByteEdit = (usize, usize, String);

/// A renaming of a package in the view at `place`: where it moves to,
/// and whether the packages below it move too (the setting
/// `renameMovesSubpackages`).
pub(super) struct Renaming<'a> {
    /// The view.
    pub place: usize,
    /// The new directory, name and path.
    pub moving: &'a Moving,
    /// Whether the packages below move too.
    pub moves: bool,
}

/// A package that a renaming moves: the package, its new import path
/// and its name after the renaming.
struct Target {
    /// The package.
    renamed: Arc<Package>,
    /// Its new import path.
    path: String,
    /// Its name after the renaming.
    name: String,
}

/// The edits of a renaming of a package: those by their offsets in
/// the text of each file as it is read, by its URI, and those of the
/// checked importers that rename an import.
#[derive(Default)]
pub(super) struct Edited {
    /// Edits by the bytes they replace in each file's text.
    pub texts: BTreeMap<String, Vec<ByteEdit>>,
    /// The renamings of imports in the checked importers.
    pub pending: Pending,
}

impl Edited {
    /// Adds the edit of the bytes from `start` to `end` of `uri`.
    pub fn add(&mut self, uri: &str, (start, end): (usize, usize), new: String) {
        let edits = self.texts.entry(uri.to_owned()).or_default();
        edits.push((start, end, new));
    }
}

/// gopls's error where a package has no module.
fn moduleless(path: &str) -> ResponseError<'static> {
    ResponseError::new(
        0,
        format!(
            "cannot rename package: missing module information for package {}",
            quote(path)
        ),
    )
}

/// Adds to `edited` the renaming to `name` of the package clause of
/// every file of `package`: gopls's `renamePackageClause`.
fn clause<W>(
    server: &Server<W>,
    package: &Package,
    name: &str,
    edited: &mut Edited,
) -> Result<(), ResponseError<'static>> {
    for uri in &package.compiled_go_files {
        let found = lookup::with_text(server, uri.as_str(), |text, _| header::header(text));
        if let Some(found) = found.or_else(failed)? {
            edited.add(uri.as_str(), found.name, name.to_owned());
        }
    }
    Ok(())
}

/// Adds to `edited` the edits that `renaming` the package `old`
/// makes: gopls's `updatePackageDeclsAndImports`.
///
/// # Errors
///
/// gopls's words where the package cannot be renamed, and conflicts
/// that renaming an import makes.
pub(super) fn declared<W: Write + Send>(
    server: &mut Server<W>,
    renaming: &Renaming<'_>,
    old: &Package,
    edited: &mut Edited,
) -> Result<(), ResponseError<'static>> {
    let Renaming {
        place,
        moving,
        moves,
    } = *renaming;
    if moving.name.ends_with("_test") {
        return failed("cannot rename to _test package");
    }
    let old_path = old.pkg_path.as_str();
    let module = old.module.as_ref().ok_or_else(|| moduleless(old_path))?;
    if module.path == old_path {
        return failed(format!(
            "cannot rename package: module path {} is the same as the package path, so renaming the package directory would have no effect",
            quote(&module.path)
        ));
    }
    diagnose::await_loaded(server, place);
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let tested = format!("{old_path}_test");
    let mut renamings = Vec::new();
    for package in view.packages.graph.packages() {
        let path = package.pkg_path.as_str();
        if path == tested {
            clause(server, package, &format!("{}_test", moving.name), edited)?;
            continue;
        }
        let affected = if moves {
            in_dir(old_path, path)
        } else {
            path == old_path
        };
        if !affected {
            continue;
        }
        let theirs = package.module.as_ref().ok_or_else(|| moduleless(path))?;
        if theirs.path != module.path {
            continue;
        }
        let suffix = path.strip_prefix(old_path).unwrap_or_default();
        let mut name = package.name.as_str();
        if path == old_path {
            name = &moving.name;
            clause(server, package, name, edited)?;
        }
        renamings.push(Target {
            renamed: Arc::clone(package),
            path: format!("{}{suffix}", moving.path),
            name: name.to_owned(),
        });
    }
    for target in &renamings {
        imports(server, place, target, edited)?;
    }
    Ok(())
}

/// The ID of the package that `package` imports as `path`.
fn import_of<'a>(package: &'a Package, path: &str) -> Option<&'a Id> {
    let imports = package.deps_by_imp_path.iter();
    let found = imports
        .clone()
        .find(|import| import.path.as_str() == path)?;
    found.to.as_ref()
}

/// Adds to `edited` the edits that the package of `target` makes in
/// the packages that import it in the view at `place`: gopls's
/// `renameImports`.
fn imports<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    target: &Target,
    edited: &mut Edited,
) -> Result<(), ResponseError<'static>> {
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let mut importers = BTreeSet::new();
    dependents::reverse(&view.packages, &target.renamed.id, false, &mut importers);
    let mut unnamed = Vec::new();
    for id in importers {
        let Some(importer) = view.packages.graph.package(id.as_str()) else {
            continue;
        };
        if !between(importer) && paths(server, place, importer, target, edited)? {
            unnamed.push(Arc::clone(importer));
        }
    }
    if target.name == target.renamed.name {
        return Ok(());
    }
    for importer in unnamed {
        named(server, place, &importer, target, edited)?;
    }
    Ok(())
}

/// Adds to `edited` the new path of each import of the package of
/// `target` in the files of `importer`, and says whether one of them
/// has no name of its own.
fn paths<W>(
    server: &Server<W>,
    place: usize,
    importer: &Package,
    target: &Target,
    edited: &mut Edited,
) -> Result<bool, ResponseError<'static>> {
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let mut unnamed = false;
    for uri in &importer.compiled_go_files {
        let read = lookup::with_text(server, uri.as_str(), |text, _| header::imports(text));
        let (_, list) = read.or_else(failed)?;
        let ours = list
            .iter()
            .filter(|import| import_of(importer, &import.path) == Some(&target.renamed.id));
        for import in ours {
            if !allowed(
                importer.pkg_path.as_str(),
                &target.path,
                view.definition.kind,
            ) {
                return failed("invalid: package move would result in illegal internal import");
            }
            unnamed |= !import.named;
            edited.add(uri.as_str(), import.path_span, quote(&target.path));
        }
    }
    Ok(unnamed)
}

/// Adds to `edited` the renaming to the new name of `target`, or a
/// free name made from it, of every import without a name of its own
/// of its package in the checked package `importer`.
fn named<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    importer: &Package,
    target: &Target,
    edited: &mut Edited,
) -> Result<(), ResponseError<'static>> {
    let files = Files::checked(server, place, importer)?;
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let units = files.units();
    let package = files.package(&units, view.typed.store());
    for (unit, file) in files.parsed.iter().enumerate() {
        let tree = file.tree();
        for spec in tree.ids::<ImportSpec>() {
            let at = tree.get(spec);
            if at.name.is_some() {
                continue;
            }
            let value = tree.get(at.path).value(file.src());
            let written = unquote_bytes(&value).unwrap_or_default();
            let written = String::from_utf8_lossy(&written).into_owned();
            if import_of(importer, &written) != Some(&target.renamed.id) {
                continue;
            }
            match rename::imported(&package, unit, spec, &target.name) {
                Ok(Imported::Edits(edits)) => edited.pending.add(&files, edits)?,
                Ok(Imported::Conflicts(conflicts)) => {
                    return failed(conflicted(server, place, &conflicts));
                }
                Err(_) => return failed(ODD),
            }
        }
    }
    Ok(())
}
