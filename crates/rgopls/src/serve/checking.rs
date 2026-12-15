//! The types of the packages a view works on, as its diagnosis asks
//! for them: gopls's `Snapshot.PackageDiagnostics`, and what the rest
//! of its `diagnose` does with packages that this server does not do
//! yet. Also the checked package of a file, as a request about the
//! file asks for it.

use std::io::Write;
use std::sync::Arc;

use gocheck::{Checked, FileInfo};
use gomodfile::File;
use gotypes::PkgId;
use jsonrpc::ResponseError;

use super::client::Level;
use super::diagnose::path;
use super::diagnostics::{COMPILER, Coded, Diagnostic, ERROR, Related, Report, SYNTAX};
use super::options::Ability;
use super::orphans;
use super::server::Server;
use super::view::View;
use crate::metadata::{Id, Package};
use crate::settings::Text;
use crate::typecheck::{Finder, Finding};
use crate::views::Source as _;

/// What the server says where gopls checks the types of a package
/// that is not checked here.
pub const UNCHECKED: &str = "rgopls: checking the types of packages is not built yet";

/// What the server says where gopls would run `go mod tidy` and that
/// may have something to say.
pub const UNTIDIED: &str = "rgopls: tidying go.mod files is not built yet";

/// What the editor is told of the finding `finding` in a view whose
/// setting `linkTarget` is `site`.
fn told(finding: &Finding, site: &Arc<str>) -> Diagnostic {
    let source = match finding.finder {
        Finder::Parser => SYNTAX,
        Finder::Checker => COMPILER,
    };
    let coded = |code| Coded {
        code,
        site: Arc::clone(site),
    };
    let related = |related: &crate::typecheck::Related| Related {
        uri: Arc::clone(related.uri.text()),
        range: related.range,
        message: related.message.clone(),
    };
    Diagnostic {
        code: finding.code.map(coded),
        related: finding.related.iter().map(related).collect(),
        ..Diagnostic::new(finding.range, ERROR, source, finding.message.clone())
    }
}

/// Whether the `go` command found nothing wrong with `package` or
/// with what it imports. What it found is told with the errors of the
/// checker, which is not built.
const fn listed_whole(package: &Package) -> bool {
    package.errors.is_empty() && package.deps_errors.is_empty()
}

/// Checks the types of the packages `ids` of the view at `place` and
/// adds what is wrong with them to `report`: gopls's
/// `Snapshot.PackageDiagnostics`. With `every`, each file for the
/// compiler of a checked package is in the report then, with or
/// without something wrong. A package that cannot be checked yet is
/// left out, and the server says so once.
pub fn packages<W: Write>(
    server: &mut Server<W>,
    place: usize,
    ids: &[Id],
    every: bool,
    report: &mut Report,
) {
    let Some(view) = server.views.get_mut(place) else {
        return;
    };
    let site: Arc<str> = view.folder.settings.text(Text::LINK_TARGET).into();
    let graph = &view.packages.graph;
    let whole = |id: &&Id| {
        graph
            .package(id.as_str())
            .is_some_and(|package| listed_whole(package))
    };
    let checkable: Vec<&Id> = ids.iter().filter(whole).collect();
    let (typed, request) = view.checker(server.options.can(Ability::RelatedInformation));
    let found = typed.diagnose(request, &server.session, &checkable);
    let graph = &view.packages.graph;
    let mut all = checkable.len() == ids.len();
    for (id, findings) in checkable.iter().zip(found) {
        let Some(findings) = findings else {
            all = false;
            continue;
        };
        let files = graph.package(id.as_str()).filter(|_| every);
        for uri in files.iter().flat_map(|package| &package.compiled_go_files) {
            report.entry(uri.as_str().to_owned()).or_default();
        }
        for finding in &*findings {
            let said = report.entry(finding.uri.as_str().to_owned()).or_default();
            said.push(told(finding, &site));
        }
    }
    if !all {
        server.link.log(Level::Error, UNCHECKED);
    }
}

/// Whether gopls's `go mod tidy` has nothing to say of `view`: no
/// `go.mod` file of it requires a module, and no package it works on
/// imports one that is missing.
fn tidy<W>(server: &Server<W>, view: &View) -> bool {
    let requires = |gomod: &str| {
        let content = server.session.read(gomod);
        let parsed = content.map(|content| File::parse(&path(gomod), &content));
        !matches!(parsed, Ok(Ok(file)) if file.requires.is_empty())
    };
    let packages = &view.packages;
    let lacks = |(id, _): &(Id, _)| {
        let package = packages.graph.package(id.as_str());
        package.is_some_and(|package| package.deps_by_imp_path.iter().any(|to| to.to.is_none()))
    };
    !view.mod_files().any(requires) && !packages.workspace.iter().any(lacks)
}

/// What gopls's `diagnose` says of the packages the view at `place`
/// works on, added to `report`: the errors of the parser and of the
/// type checker in every package with a file for the compiler that a
/// list of the whole view would not leave out. gopls also runs `go
/// mod tidy` and its analyzers there. The analyzers are not built,
/// and where `go mod tidy` may say something the server says that
/// this is not built.
pub fn workspace<W: Write>(server: &mut Server<W>, place: usize, report: &mut Report) {
    let Some(view) = server.views.get(place) else {
        return;
    };
    if !tidy(server, view) {
        server.link.log(Level::Error, UNTIDIED);
    }
    let kept = |package: &Package| {
        let mut files = package.compiled_go_files.iter();
        files.any(|uri| !view.ignores(uri.as_str()))
    };
    let graph = &view.packages.graph;
    let ids = view.packages.workspace.iter().map(|(id, _)| id);
    let ids: Vec<Id> = ids
        .filter(|id| {
            graph
                .package(id.as_str())
                .is_some_and(|package| kept(package))
        })
        .cloned()
        .collect();
    packages(server, place, &ids, false, report);
}

/// The package of a file after the check, for a request about the
/// file.
pub struct Held {
    /// What the checker found in the package.
    checked: Arc<Checked>,
    /// Where the file is among the files of the package.
    at: usize,
    /// What the `go` command listed of the package.
    package: Arc<Package>,
}

impl Held {
    /// What the `go` command listed of the package.
    pub fn package(&self) -> &Package {
        &self.package
    }

    /// What the checker found in the package.
    pub const fn checked(&self) -> &Arc<Checked> {
        &self.checked
    }

    /// The package among the types of the view.
    pub fn pkg(&self) -> PkgId {
        self.checked.pkg
    }

    /// What the checker found in the file.
    pub fn info(&self) -> Option<&FileInfo> {
        self.checked.files.get(self.at)
    }
}

/// The checked package that a request about the Go file `uri`, as
/// the editor names it, works on in the view at `place`: the one with the
/// fewest files for the compiler, after the `go` command is asked
/// about a file without a package. gopls's `NarrowestPackageForFile`.
/// The inner error is gopls's, for a file that has no package.
///
/// # Errors
///
/// [`UNCHECKED`] for a package that is not checked here.
pub fn package_of<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    uri: &str,
) -> Result<Result<Held, String>, ResponseError<'static>> {
    let unchecked = || ResponseError::new(0, UNCHECKED.to_owned());
    orphans::seek(server, place, uri);
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let Some(package) = view.packages.narrowest(uri) else {
        return Ok(Err(format!("no package metadata for file {uri}")));
    };
    let files = &package.compiled_go_files;
    let at = files.iter().position(|file| file.as_str() == uri);
    let at = at.filter(|_| listed_whole(package)).ok_or_else(unchecked)?;
    let id = package.id.clone();
    let package = view.packages.graph.package(id.as_str()).cloned();
    Ok(Ok(Held {
        checked: inspected(server, place, &id).ok_or_else(unchecked)?,
        at,
        package: package.ok_or_else(unchecked)?,
    }))
}

/// The checked package of [`package_of`], with gopls's error for a
/// file that has no package as the answer of the request.
///
/// # Errors
///
/// That error, and [`UNCHECKED`] for a package that is not checked
/// here.
pub fn held<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    uri: &str,
) -> Result<Held, ResponseError<'static>> {
    package_of(server, place, uri)?.map_err(|error| ResponseError::new(0, error))
}

/// The package of the store that a check of the package `id` of the
/// view at `place` made, after a check if none stands, without what
/// the checker found in its files. Nothing for a package that is not
/// checked here.
pub fn pkg_of<W: Write>(server: &mut Server<W>, place: usize, id: &Id) -> Option<PkgId> {
    let related = server.options.can(Ability::RelatedInformation);
    let view = server.views.get_mut(place)?;
    let (typed, request) = view.checker(related);
    typed.pkg_of(request, &server.session, id)
}

/// What the checker found in the package `id` of the view at
/// `place`, after a check if none stands: gopls's
/// `Snapshot.TypeCheck` of one package. Nothing for a package that is
/// not checked here. Asking for a package after those it imports
/// saves checks: a package that kept nothing is checked again, and
/// what imports it after that.
pub fn inspected<W: Write>(server: &mut Server<W>, place: usize, id: &Id) -> Option<Arc<Checked>> {
    let related = server.options.can(Ability::RelatedInformation);
    let view = server.views.get_mut(place)?;
    let (typed, request) = view.checker(related);
    typed.inspect(request, &server.session, id)
}
