//! `textDocument/prepareRename` and `textDocument/rename`: gopls's
//! `internal/server/rename.go`, and what its `golang.PrepareRename`
//! and `golang.Rename` read besides the file asked about: the
//! package of the file and the files of that package, and for an
//! object that other packages can name those packages too.

mod global;
mod written;

use std::io::Write;
use std::sync::Arc;

use gocheck::Checked;
use gosyntax::literal::quote;
use gotypes::Store;
use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::Range;

use self::written::{Changes, Pending, conflicted, written_changes, written_prepared};
use super::checking::{self, UNCHECKED};
use super::location::{self, failed};
use super::lookup::{self, Asked};
use super::options::Ability;
use super::orphans;
use super::packages::between;
use super::server::Server;
use crate::golang::File;
use crate::golang::find::innermost;
use crate::golang::header;
use crate::golang::rename::{self, Ordinary, Package, Prepared, Refusal, Unbuilt, Unit};
use crate::kind::Kind;
use crate::metadata;

/// What rgopls answers for the name of a package clause, whose
/// renaming moves the files of the package.
const PACKAGE: &str = "rgopls: renaming a package is not built yet";

/// What rgopls answers at the `func` of a declaration, where gopls
/// changes the signature.
const SIGNATURE: &str = "rgopls: changing a signature by renaming is not built yet";

/// What rgopls answers where gopls names a place of its own or
/// reports a bug.
const ODD: &str = "rgopls: renamings that gopls cannot place are not built yet";

/// What rgopls answers for a file whose text gopls changes ten times
/// and then logs.
const STUCK: &str = "rgopls: renaming in a file that gopls changes ten times is not built yet";

/// That a package is not checked, as the answer of a request.
fn unchecked() -> ResponseError<'static> {
    ResponseError::new(0, UNCHECKED.to_owned())
}

/// gopls's error for a file that is no Go file.
fn go_only(asked: &Asked<'_>) -> Result<(), ResponseError<'static>> {
    if asked.kind == Some(Kind::Go) {
        return Ok(());
    }
    failed(format!(
        "cannot rename in file of type {}",
        Kind::name(asked.kind)
    ))
}

/// What a refusal says, as the answer of a request.
fn refused<T>(refusal: Refusal) -> Result<T, ResponseError<'static>> {
    match refusal {
        Refusal::Said(text) => failed(text),
        Refusal::Unbuilt(unbuilt) => failed(match unbuilt {
            Unbuilt::Signature => SIGNATURE,
            Unbuilt::Odd => ODD,
        }),
    }
}

/// The files of a checked package, as the checker read them.
struct Files {
    /// Their URIs, in the order of the package.
    uris: Vec<String>,
    /// Their texts and trees.
    parsed: Vec<Arc<File>>,
    /// What the checker found in them.
    checked: Arc<Checked>,
}

impl Files {
    /// The files of `package`, which `checked` holds.
    fn of<W>(
        server: &Server<W>,
        package: &metadata::Package,
        checked: Arc<Checked>,
    ) -> Result<Self, ResponseError<'static>> {
        let uris: Vec<String> = package
            .compiled_go_files
            .iter()
            .map(|uri| uri.as_str().to_owned())
            .collect();
        let files = uris.iter().map(|uri| server.session.go_file(uri));
        let files = files.collect::<Result<Vec<_>, _>>().or_else(failed)?;
        Ok(Self {
            uris,
            parsed: files,
            checked,
        })
    }

    /// The files of `package` as the view at `place` checks them.
    fn checked<W: Write + Send>(
        server: &mut Server<W>,
        place: usize,
        package: &metadata::Package,
    ) -> Result<Self, ResponseError<'static>> {
        let checked = checking::inspected(server, place, &package.id).ok_or_else(unchecked)?;
        Self::of(server, package, checked)
    }

    /// The package of a renaming in them, of the `units` they make.
    fn package<'a>(&'a self, units: &'a [Unit<'a>], store: &'a Store) -> Package<'a> {
        Package {
            units,
            store,
            pkg: self.checked.pkg,
            flaw: self.flaw(units),
        }
    }

    /// The base name of the first file with a syntax error, or else of
    /// the file of the first type error: what gopls names when it
    /// cannot rename a method in a package with errors.
    fn flaw(&self, units: &[Unit<'_>]) -> Option<&str> {
        let broken = self
            .parsed
            .iter()
            .position(|file| !file.errors().is_empty());
        let at = broken.or_else(|| {
            let pos = u32::try_from(self.checked.errors.first()?.pos.offset()).ok()?;
            units.iter().rposition(|unit| unit.shift <= pos)
        })?;
        let uri = self.uris.get(at)?;
        Some(uri.rsplit('/').next().unwrap_or(uri))
    }

    /// Where the file `uri` is among them.
    fn at(&self, uri: &str) -> Result<usize, ResponseError<'static>> {
        let at = self.uris.iter().position(|one| one == uri);
        at.filter(|&at| self.checked.files.get(at).is_some())
            .ok_or_else(unchecked)
    }

    /// The units of a renaming in them.
    fn units(&self) -> Vec<Unit<'_>> {
        let files = self.parsed.iter().map(|file| &**file);
        let shifts = rename::shifts(self.checked.base, files);
        let parts = self.parsed.iter().zip(&self.checked.files).zip(shifts);
        parts
            .map(|((file, info), shift)| Unit { file, info, shift })
            .collect()
    }
}

/// gopls's answer of `prepareRename` at the name of a package clause:
/// the range of the name, with the path of the package.
fn package_prepared<W: Write + Send>(server: &mut Server<W>, place: usize, uri: &str) -> Reply {
    if !server.options.can(Ability::RenameFiles) {
        return failed("can't rename package: LSP client does not support file renaming");
    }
    orphans::seek(server, place, uri);
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let Some(package) = view.packages.narrowest(uri) else {
        return failed(format!("no package metadata for file {uri}"));
    };
    let path = package.pkg_path.as_str();
    if package.name.as_str() == "main" {
        return failed("can't rename package \"main\"");
    }
    if package.name.as_str().ends_with("_test") {
        return failed("can't rename x_test packages");
    }
    let Some(module) = &package.module else {
        let path = quote(path);
        return failed(format!(
            "can't rename package: missing module information for package {path}"
        ));
    };
    if module.path.as_str() == path {
        let (path, module) = (quote(path), quote(module.path.as_str()));
        return failed(format!(
            "can't rename package: package path {path} is the same as module path {module}"
        ));
    }
    let path = path.to_owned();
    let range = lookup::with_text(server, uri, |text, lines| {
        let name = header::header(text)?.name;
        location::mapper(text, lines)
            .offset_range(name.0, name.1)
            .ok()
    });
    let range = range
        .or_else(failed)?
        .ok_or_else(|| ResponseError::new(0, ODD.to_owned()))?;
    Ok(written_prepared(&Prepared {
        range,
        placeholder: path,
    }))
}

/// The range and the text that an editor may rename at the selection
/// that `params` name in their file, as JSON: gopls's
/// `PrepareRename`. Where gopls offers nothing, without an error for
/// the editor, the answer is `null`.
///
/// # Errors
///
/// gopls's for a session without a view for the file, a file that is
/// no Go file, the name of a package that cannot be renamed, and
/// where the package is not checked here.
pub fn prepared<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let asked = lookup::place(server, params)?;
    go_only(&asked)?;
    let (place, uri, selection) = (asked.view, asked.uri, asked.selection);
    let named = lookup::with_text(server, uri, |text, lines| {
        header::names_package(text, &location::mapper(text, lines), selection)
    });
    if named.or_else(failed)? {
        return package_prepared(server, place, uri);
    }
    let Ok(held) = checking::package_of(server, place, uri)? else {
        return Ok(String::new());
    };
    let files = Files::of(server, held.package(), Arc::clone(held.checked()))?;
    let unit = files.at(uri)?;
    let file = files.parsed.get(unit).ok_or_else(unchecked)?;
    if file.stuck() {
        return failed(STUCK);
    }
    let Ok(part) = file.positions(selection) else {
        return Ok(String::new());
    };
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let units = files.units();
    let package = files.package(&units, view.typed.store());
    Ok(rename::prepare(&package, unit, part)
        .map_or_else(String::new, |found| written_prepared(&found)))
}

/// The edits that rename to the `newName` of `params` what their
/// selection names, as JSON: gopls's `Rename`, as a
/// `WorkspaceEdit` with a change of each file that it edits.
///
/// # Errors
///
/// gopls's for a session without a view for the file, a file that is
/// no Go file or has no package, a selection outside the file, a new
/// name that is no identifier, what cannot be renamed and the
/// conflicts a renaming would make; and where it is not built: the
/// name of a package, the `func` of a declaration, methods, objects
/// that other packages can name, and a package that is not checked
/// here.
pub fn renamed<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let asked = lookup::place(server, params)?;
    go_only(&asked)?;
    let new = params.and_then(|params| params.at(&["newName"]));
    let new = new.map_or("", Value::text);
    let (place, uri, selection) = (asked.view, asked.uri, asked.selection);
    checking::held(server, place, uri)?;
    let file = server.session.go_file(uri).or_else(failed)?;
    if file.stuck() {
        return failed(STUCK);
    }
    let part = file
        .positions(selection)
        .map_err(|error| ResponseError::new(0, error.to_string()))?;
    let path = innermost(file.tree(), file.src().len(), part.0, part.1);
    if rename::func_keyword(&path, file.tree(), part).is_some() {
        return failed(SIGNATURE);
    }
    let named = lookup::with_text(server, uri, |text, lines| {
        header::names_package(text, &location::mapper(text, lines), selection)
    });
    if named.or_else(failed)? {
        return failed(PACKAGE);
    }
    if !rename::is_valid_identifier(new) {
        return failed(format!("invalid identifier to rename: {}", quote(new)));
    }
    let changes = ordinary(server, place, uri, selection, new)?;
    Ok(written_changes(server, &changes))
}

/// gopls's `renameOrdinary` in the view at `place`: the renaming to
/// `new` of what the selection `selection` of the file `uri` names,
/// in the package of the file with the most files.
fn ordinary<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    uri: &str,
    selection: Range,
    new: &str,
) -> Result<Changes, ResponseError<'static>> {
    orphans::seek(server, place, uri);
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let mut variants = view.packages.variants(uri).into_iter();
    let widest = variants.rfind(|package| !between(package)).cloned();
    let Some(widest) = widest else {
        return failed(format!("no package metadata for file {uri}"));
    };
    let files = Files::checked(server, place, &widest)?;
    let unit = files.at(uri)?;
    let file = files.parsed.get(unit).ok_or_else(unchecked)?;
    let part = file
        .positions(selection)
        .map_err(|error| ResponseError::new(0, error.to_string()))?;
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let units = files.units();
    let package = files.package(&units, view.typed.store());
    match rename::ordinary(&package, unit, part, new).or_else(refused)? {
        Ordinary::Edits(edits) => {
            let mut pending = Pending::default();
            pending.add(&files, edits)?;
            pending.settled(server)
        }
        Ordinary::Global(target) => global::renamed(server, place, &target, new),
        Ordinary::Conflicts(conflicts) => failed(conflicted(server, place, &conflicts)),
        Ordinary::Embedded(pos, len) => {
            let found = location::of_name(server, view, pos, len);
            let found = found.unwrap_or_else(|| failed(ODD))?;
            ordinary(server, place, &found.uri, found.range, new)
        }
    }
}
