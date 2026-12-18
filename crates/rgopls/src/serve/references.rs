//! `textDocument/references`: gopls's `internal/server/references.go`,
//! and what its `golang.References` reads besides the file asked
//! about: the packages that hold the declaration, those that import
//! them, and the files of both.

use std::collections::BTreeSet;
use std::io::Write;
use std::sync::Arc;

use gocheck::{Checked, FileInfo};
use gosyntax::literal::quote;
use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::Range;

use super::checking::{self, UNCHECKED};
use super::correspond::{self, Widened};
use super::dependents;
use super::diagnose;
use super::location::{self, Location, failed, written};
use super::lookup::{self, Asked, Read, UNPLACED};
use super::package_references;
use super::packages::between;
use super::server::Server;
use crate::golang::File;
use crate::golang::header;
use crate::golang::references::{self, External, Global, Lost, Subject, Target};
use crate::kind::Kind;
use crate::metadata::Package;

/// What rgopls answers for an assembly file, whose references gopls
/// finds with its own reading of assembly.
const ASSEMBLY: &str = "rgopls: references in assembly files are not built yet";

/// What rgopls answers for a template file, whose references gopls
/// finds with its own parser of templates.
const TEMPLATE: &str = "rgopls: references in template files are not built yet";

/// What rgopls answers for a `go.mod` file, where gopls looks for the
/// imports of a required module.
const MODULE: &str = "rgopls: references in go.mod files are not built yet";

/// What rgopls answers for a file whose text gopls changes ten times
/// and then logs.
const STUCK: &str = "rgopls: references in a file that gopls changes ten times are not built yet";

/// What rgopls answers where an object was made for an instance of a
/// generic type.
const GENERIC: &str = "rgopls: references to objects of generic types are not built yet";

/// What rgopls answers for an object of a package scope where a
/// package to search has assembly files, which gopls reads for names
/// of that scope.
const ASSEMBLED: &str = "rgopls: references in packages with assembly files are not built yet";

/// What rgopls answers for an object whose declaration is in no file
/// of a package whose check stands.
const ODD: &str = "rgopls: references to objects without a place in a file are not built yet";

/// A place that names what was asked about.
pub struct Reference {
    /// Whether it declares it.
    pub declaration: bool,
    pub location: Location,
}

/// The references a search finds, or what the request says instead.
pub type Found = Result<Vec<Reference>, ResponseError<'static>>;

/// What was made of a file, with the references in it.
type Scanned<T> = Result<(T, Vec<Reference>), ResponseError<'static>>;

/// What the request says of `lost`.
fn lost(lost: Lost) -> ResponseError<'static> {
    let text = match lost {
        Lost::Position(error) => error.to_string(),
        Lost::Missing(text) => text,
        Lost::Unplaced => UNPLACED.to_owned(),
        Lost::Generic => GENERIC.to_owned(),
    };
    ResponseError::new(0, text)
}

/// That a package is not checked, as the answer of a request.
pub fn unchecked() -> ResponseError<'static> {
    ResponseError::new(0, UNCHECKED.to_owned())
}

/// Whether the text of the file `uri` holds `name`. A file that does
/// not hold the name of an object has no identifier that uses it.
fn holds<W>(server: &Server<W>, uri: &str, name: &str) -> Result<bool, ResponseError<'static>> {
    let (name, len) = (name.as_bytes(), name.len().max(1));
    lookup::with_text(server, uri, |text, _| {
        text.windows(len).any(|part| part == name)
    })
    .or_else(failed)
}

/// Whether each file of `package` for the compiler holds `name`.
fn holding<W>(
    server: &Server<W>,
    package: &Package,
    name: &str,
) -> Result<Vec<bool>, ResponseError<'static>> {
    let files = &package.compiled_go_files;
    let holding = files.iter().map(|file| holds(server, file.as_str(), name));
    holding.collect()
}

/// A search for the references to an object: where it is declared
/// and the packages to look in.
struct Search {
    /// The file that declares the object.
    uri: String,
    /// Where in the text of that file, as it was checked.
    offset: usize,
    /// The packages of that file, but for those between a test and
    /// the package under test, whose uses the others have too.
    local: Vec<Arc<Package>>,
    /// The name of the object, when other packages can name it.
    name: Option<String>,
    /// The path of the package and of the object of what other
    /// packages name then: the object, and for a method the methods
    /// that correspond to it.
    targets: Vec<[String; 2]>,
    /// The packages that declare a method that corresponds, searched
    /// for uses of those methods.
    widened: Vec<Arc<Package>>,
    /// The user's own packages that can name it then, each after the
    /// packages it imports.
    importers: Vec<Arc<Package>>,
}

impl Search {
    /// The search for `target` in the view at `place`: the scope
    /// gopls's `ordinaryReferences` works out.
    fn plan<W: Write + Send>(
        server: &mut Server<W>,
        place: usize,
        target: Target,
    ) -> Result<Self, ResponseError<'static>> {
        let view = server.views.get(place).ok_or_else(unchecked)?;
        let Some(placed) = view.typed.place(target.pos) else {
            return failed(ODD);
        };
        let (uri, offset) = (placed.uri.as_str().to_owned(), placed.offset);
        let variants: Vec<Arc<Package>> =
            view.packages.variants(&uri).into_iter().cloned().collect();
        let Some(first) = variants.first() else {
            return failed(format!("no packages for file {}", quote(&uri)));
        };
        let package = first.pkg_path.as_str().to_owned();
        if target.path.is_some() {
            // gopls asks for the packages that a change made stale
            // before it looks for those that import one.
            diagnose::await_loaded(server, place);
        }
        let widened = match target.method.filter(|_| target.path.is_some()) {
            Some(method) => correspond::widen(server, place, method)?,
            None => Widened::default(),
        };
        let packages = &server.views.get(place).ok_or_else(unchecked)?.packages;
        let mut scope = BTreeSet::new();
        if target.path.is_some() {
            for variant in &variants {
                dependents::of(packages, &variant.id, !target.package_level, &mut scope);
            }
        }
        for id in &widened.packages {
            dependents::of(packages, id, true, &mut scope);
        }
        let importers = dependents::imports_first(packages, &scope);
        let local = variants.into_iter().filter(|variant| !between(variant));
        let local: Vec<Arc<Package>> = local.collect();
        let assembled = |package: &Arc<Package>| !package.asm_files.is_empty();
        if target.package_level && local.iter().chain(&importers).any(assembled) {
            return failed(ASSEMBLED);
        }
        let ids = widened.packages.iter();
        let widened_packages = ids.filter_map(|id| packages.graph.package(id.as_str()).cloned());
        let widened_packages = widened_packages.collect();
        let (name, targets) = match target.path {
            Some((name, path)) => {
                let mut targets = vec![[package, path]];
                widened
                    .targets
                    .into_iter()
                    .for_each(|target| correspond::add(&mut targets, target));
                (Some(name), targets)
            }
            None => (None, Vec::new()),
        };
        Ok(Self {
            uri,
            offset,
            local,
            name,
            targets,
            widened: widened_packages,
            importers,
        })
    }

    /// The references the search finds, after the checks of the
    /// packages it looks in.
    fn run<W: Write>(&self, server: &mut Server<W>, place: usize) -> Found {
        let mut found = Vec::new();
        for package in &self.local {
            let checked = checking::inspected(server, place, &package.id).ok_or_else(unchecked)?;
            self.in_package(&Scan::new(server, place, package, &checked)?, &mut found)?;
        }
        let Some(name) = &self.name else {
            return Ok(found);
        };
        for package in &self.widened {
            found.extend(self.in_widened(server, place, package, name)?);
        }
        let global = Global {
            name,
            targets: &self.targets,
        };
        for package in &self.importers {
            let holding = holding(server, package, name)?;
            // A package without the name in a file need not be
            // checked.
            if !holding.contains(&true) {
                continue;
            }
            let checked = checking::inspected(server, place, &package.id).ok_or_else(unchecked)?;
            let scan = Scan::new(server, place, package, &checked)?;
            let mut search = External::new(global);
            for (at, _) in holding.iter().enumerate().filter(|(_, holds)| **holds) {
                let store = scan.store;
                let uses =
                    scan.file(at, |file, info, uses| search.uses(file, info, store, uses))?;
                found.extend(uses.1);
            }
        }
        Ok(found)
    }

    /// The uses of the methods that correspond in `package`, which
    /// declares one: gopls's search of a package of its `expansions`.
    fn in_widened<W: Write>(
        &self,
        server: &mut Server<W>,
        place: usize,
        package: &Package,
        name: &str,
    ) -> Result<Vec<Reference>, ResponseError<'static>> {
        let mut found = Vec::new();
        let path = package.pkg_path.as_str();
        let paths: Vec<&str> = self
            .targets
            .iter()
            .filter(|[at, _]| at == path)
            .map(|[_, object]| object.as_str())
            .collect();
        let holding = holding(server, package, name)?;
        let checked = checking::inspected(server, place, &package.id).ok_or_else(unchecked)?;
        let scan = Scan::new(server, place, package, &checked)?;
        for (at, _) in holding.iter().enumerate().filter(|(_, holds)| **holds) {
            let store = scan.store;
            let uses = scan.file(at, |file, info, uses| {
                references::owned((file, info, store), checked.pkg, name, &paths, uses);
                Ok(())
            })?;
            found.extend(uses.1);
        }
        Ok(found)
    }

    /// Adds to `found` the declaration and the uses of the object in
    /// the package of `scan`, which has the file that declares it:
    /// the local search of gopls's `ordinaryReferences`.
    fn in_package<W>(
        &self,
        scan: &Scan<'_, W>,
        found: &mut Vec<Reference>,
    ) -> Result<(), ResponseError<'static>> {
        let files = &scan.package.compiled_go_files;
        let Some(at) = files.iter().position(|file| file.as_str() == self.uri) else {
            let id = scan.package.id.as_str();
            return failed(format!("no parsed file for {} in {id}", self.uri));
        };
        let store = scan.store;
        let (declared, uses) = scan.file(at, |file, info, uses| {
            let declared = references::declared(file, info, store, self.offset)?;
            references::uses(file, info, store, &declared, uses)?;
            Ok(declared)
        })?;
        found.push(Reference {
            declaration: true,
            location: Location {
                uri: self.uri.clone(),
                range: declared.range,
            },
        });
        found.extend(uses);
        for (other, file) in files.iter().enumerate() {
            if other == at || !holds(scan.server, file.as_str(), &declared.name)? {
                continue;
            }
            let search = |file: &File, info: &FileInfo, uses: &mut Vec<Range>| {
                references::uses(file, info, store, &declared, uses)
            };
            found.extend(scan.file(other, search)?.1);
        }
        Ok(())
    }
}

/// A checked package whose files are read for uses of an object.
struct Scan<'a, W> {
    server: &'a Server<W>,
    package: &'a Package,
    /// What the checker found in it.
    checked: &'a Checked,
    /// The objects it names.
    store: &'a gotypes::Store,
}

impl<'a, W> Scan<'a, W> {
    /// The package `package` of the view at `place` after its check
    /// `checked`.
    fn new(
        server: &'a Server<W>,
        place: usize,
        package: &'a Package,
        checked: &'a Checked,
    ) -> Result<Self, ResponseError<'static>> {
        let view = server.views.get(place).ok_or_else(unchecked)?;
        Ok(Self {
            server,
            package,
            checked,
            store: view.typed.store(),
        })
    }

    /// What `answer` makes of the file at `at` among the files of the
    /// package, of what the checker found in it and of a list for
    /// the parts of the file that use an object, with those parts as
    /// references.
    fn file<T, F>(&self, at: usize, answer: F) -> Scanned<T>
    where
        F: FnOnce(&File, &FileInfo, &mut Vec<Range>) -> Result<T, Lost>,
    {
        let file = self.package.compiled_go_files.get(at);
        let Some((uri, info)) = file.zip(self.checked.files.get(at)) else {
            return Err(unchecked());
        };
        let mut uses = Vec::new();
        let made = match lookup::parse_go(self.server, uri.as_str(), |file| {
            answer(file, info, &mut uses)
        }) {
            Read::Go(made) => made.map_err(lost)?,
            Read::Other(_) => return Err(unchecked()),
            Read::Unread(error) => return failed(error),
        };
        let uses = uses.into_iter().map(|range| Reference {
            declaration: false,
            location: Location {
                uri: uri.as_str().to_owned(),
                range,
            },
        });
        Ok((made, uses.collect()))
    }
}

/// The references to the object that the selection `asked` names in
/// its Go file: gopls's `ordinaryReferences`.
fn of_object<W: Write + Send>(server: &mut Server<W>, asked: Asked<'_>) -> Found {
    let selection = asked.selection;
    let (subject, _) = lookup::in_checked(server, &asked, |file, at| {
        references::subject(file, at.info, at.view.typed.store(), selection)
    })?;
    let subject = match subject {
        Read::Go(Some(subject)) => subject.map_err(lost)?,
        Read::Go(None) => return failed(STUCK),
        Read::Other(_) => return failed(UNCHECKED),
        Read::Unread(error) => return failed(error),
    };
    let target = match subject {
        Subject::Builtin(name) => {
            let name = quote(&name);
            return failed(format!("references to builtin {name} are not supported"));
        }
        Subject::Object(target) => target,
    };
    Search::plan(server, asked.view, target)?.run(server, asked.view)
}

/// The places that name what the selection `params` name in their
/// file names, as JSON: the declarations first if the editor asks for
/// them, each list in the order of the files and their texts. The
/// answer of a Go file is a list, also without a place, and of a file
/// of another kind `null`.
///
/// # Errors
///
/// gopls's for a session without a view for the file, a file without
/// a package, a position outside the file, a place that names no
/// object and a built-in, and where references are not built: in
/// assembly, template and `go.mod` files, to objects of
/// a package scope where assembly files may name them, and in a
/// package whose types are not checked here.
pub fn locations<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let unbuilt = [
        (Kind::Asm, ASSEMBLY),
        (Kind::Tmpl, TEMPLATE),
        (Kind::Mod, MODULE),
    ];
    let Some(asked) = lookup::place_go(server, params, &unbuilt)? else {
        return Ok(String::new());
    };
    let (uri, selection) = (asked.uri, asked.selection);
    let named = lookup::with_text(server, uri, |text, lines| {
        header::names_package(text, &location::mapper(text, lines), selection)
    });
    let mut found = if named.or_else(failed)? {
        package_references::of_package(server, asked.view, uri)?
    } else {
        of_object(server, asked)?
    };
    let declarations = params.and_then(|params| params.at(&["context", "includeDeclaration"]));
    let declarations = declarations.is_some_and(Value::bool);
    found.retain(|reference| declarations || !reference.declaration);
    found.sort_by(|x, y| {
        let declared = y.declaration.cmp(&x.declaration);
        declared.then_with(|| x.location.cmp(&y.location))
    });
    let mut kept: Vec<Location> = found.into_iter().map(|found| found.location).collect();
    kept.dedup();
    if kept.is_empty() {
        return Ok("[]".to_owned());
    }
    Ok(written(&kept))
}
