//! `textDocument/implementation`: gopls's
//! `internal/server/implementation.go` and what its
//! `golang.Implementation` reads besides the file asked about: the
//! packages that declare the type or method, the other packages of
//! the view, and the file of the built-ins.

use std::io::Write;
use std::sync::Arc;

use gocheck::{Checked, FileInfo};
use gotypes::{ObjId, PkgId, Store, settled};
use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;

use super::checking::{self, UNCHECKED};
use super::location::{self, Location, failed, written};
use super::lookup::{self, Read};
use super::packages::between;
use super::server::Server;
use crate::golang::File;
use crate::golang::definition::builtin;
use crate::golang::implementation::local::{self, Unasked};
use crate::golang::implementation::msets::{self, Hit};
use crate::golang::implementation::{
    self, Asked, Refused, Relation, TypeOrMethod, funcs, type_or_method,
};
use crate::kind::Kind;
use crate::metadata::Package;

/// What rgopls answers for a file whose text gopls changes ten times
/// and then logs.
const STUCK: &str =
    "rgopls: implementations in a file that gopls changes ten times are not built yet";

/// What rgopls answers where gopls reports a bug, panics or names a
/// place of its own file set.
pub(super) const ODD: &str = "rgopls: implementations that gopls cannot place are not built yet";

/// What rgopls answers where the type `error` is among the answers in
/// a view that did not load the package `builtin`.
const NO_BUILTIN: &str =
    "rgopls: implementations of error without the package builtin are not built yet";

/// The places a request finds, or what it says instead.
type Found = Result<Vec<Location>, ResponseError<'static>>;

/// That a package is not checked, as the answer of a request.
fn unchecked() -> ResponseError<'static> {
    ResponseError::new(0, UNCHECKED.to_owned())
}

/// What the request says of `refused`.
fn refusal<T>(refused: Refused) -> Result<T, ResponseError<'static>> {
    match refused {
        Refused::Said(text) => failed(text),
        Refused::Odd => failed(ODD),
    }
}

/// What an answer made of each file of a package, by its URI.
type PerFile<T> = Result<Vec<(String, T)>, ResponseError<'static>>;

/// A package with what the checker found in it.
type Inspected = (Arc<Package>, Arc<Checked>);

/// A package with its package in the store.
type Stored = (Arc<Package>, PkgId);

/// What `answer` makes of each file of the checked package `package`
/// of the view at `place`, with the methods and underlying types of
/// instances that it needs made first.
fn each_file<W, T, F>(
    server: &mut Server<W>,
    place: usize,
    (package, checked): (&Package, &Checked),
    mut answer: F,
) -> PerFile<T>
where
    F: FnMut(&File, &FileInfo, &Store) -> T,
{
    let mut all = Vec::with_capacity(package.compiled_go_files.len());
    for (uri, info) in package.compiled_go_files.iter().zip(&checked.files) {
        let file = server.session.go_file(uri.as_str());
        let file = file.or_else(failed)?;
        let view = server.views.get_mut(place).ok_or_else(unchecked)?;
        let made = settled(view.typed.store_mut(), |store| answer(&file, info, store));
        all.push((uri.as_str().to_owned(), made));
    }
    Ok(all)
}

/// The place of the name of the object `obj` in the view at `place`.
fn named<W>(
    server: &Server<W>,
    place: usize,
    obj: ObjId,
) -> Result<Location, ResponseError<'static>> {
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let store = view.typed.store();
    let object = store
        .objects
        .get(obj)
        .ok_or_else(|| ResponseError::new(0, ODD.to_owned()))?;
    let len = store.names.get(object.name).len();
    location::of_name(server, view, object.pos, len).unwrap_or_else(|| failed(ODD))
}

/// The functions or function types of the package of the file asked
/// about that `sought` looks for: gopls's `funcUses` and `funcDefs`.
fn of_funcs<W: Write>(
    server: &mut Server<W>,
    place: usize,
    held: &checking::Held,
    sought: funcs::Sought,
) -> Found {
    let checked = Arc::clone(held.checked());
    let search =
        |file: &File, info: &FileInfo, store: &Store| funcs::search(file, info, store, sought);
    let mut found = Vec::new();
    for (uri, ranges) in each_file(server, place, (held.package(), &checked), search)? {
        let ranges = ranges.or_else(refusal)?;
        found.extend(ranges.into_iter().map(|range| Location {
            uri: uri.clone(),
            range,
        }));
    }
    Ok(found)
}

/// Where the file of the built-ins of the view at `place` declares the
/// type `error`: gopls's `errorLocation`.
fn error_location<W>(server: &Server<W>, place: usize) -> Result<Location, ResponseError<'static>> {
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let Some(uri) = view.packages.builtin.as_deref() else {
        return failed(NO_BUILTIN);
    };
    match lookup::parse_go(server, uri, |file| builtin::type_spec(file, "error")) {
        Read::Go(Some(range)) => Ok(Location {
            uri: uri.to_owned(),
            range,
        }),
        Read::Go(None) | Read::Other(_) => failed("built-in error type not found"),
        Read::Unread(error) => failed(error),
    }
}

/// The packages the search for the object `obj` looks in.
struct Search {
    /// The packages of the file that declares the object, each with
    /// the check that holds it, and the file and offset of its name.
    local: Vec<Inspected>,
    declared: Option<(String, usize)>,
    /// The other packages of the view, but those between a test and
    /// the package under test and those with the path of the object's
    /// package, each with its package in the store.
    global: Vec<Stored>,
    /// Every package that is not between a test and its package, for
    /// the methods promoted from other packages.
    all: Vec<Stored>,
}

/// The packages to search for implementations of `obj`, checked.
fn plan<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    obj: ObjId,
) -> Result<Search, ResponseError<'static>> {
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let store = view.typed.store();
    let object = *store.objects.get(obj).ok_or_else(unchecked)?;
    let path = object.pkg.and_then(|pkg| store.packages.get(pkg));
    let path = path.map_or_else(String::new, |pkg| store.names.get(pkg.path).to_owned());
    let mut search = Search {
        local: Vec::new(),
        declared: None,
        global: Vec::new(),
        all: Vec::new(),
    };
    if object.pos.is_valid() {
        let placed = view
            .typed
            .place(object.pos)
            .ok_or_else(|| ResponseError::new(0, ODD.to_owned()))?;
        let uri = placed.uri.as_str().to_owned();
        let variants: Vec<Arc<Package>> = view.packages.graph.for_file(&uri).cloned().collect();
        if variants.is_empty() {
            return failed(format!("no packages for file {uri}"));
        }
        search.declared = Some((uri, placed.offset));
        for package in variants {
            let checked = checking::inspected(server, place, &package.id).ok_or_else(unchecked)?;
            search.local.push((package, checked));
        }
    }
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let packages: Vec<Arc<Package>> = view
        .packages
        .graph
        .packages()
        .iter()
        .filter(|package| !between(package))
        .cloned()
        .collect();
    for package in packages {
        let pkg = checking::pkg_of(server, place, &package.id).ok_or_else(unchecked)?;
        if package.pkg_path.as_str() != path {
            search.global.push((Arc::clone(&package), pkg));
        }
        search.all.push((package, pkg));
    }
    Ok(search)
}

impl Search {
    /// The places of the types or methods that the local search of
    /// each package of the declaring file finds, with `error` where it
    /// relates: gopls's `localImplementations`.
    fn local<W: Write>(&self, server: &mut Server<W>, place: usize) -> Found {
        let Some((uri, offset)) = &self.declared else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        for (package, checked) in &self.local {
            let files = &package.compiled_go_files;
            let at = files.iter().position(|file| file.as_str() == uri.as_str());
            let info = at
                .and_then(|at| checked.files.get(at))
                .ok_or_else(unchecked)?;
            let file = server.session.go_file(uri).or_else(failed)?;
            let store = server.views.get(place).ok_or_else(unchecked)?.typed.store();
            let query = match local::query(&file, info, store, *offset) {
                Ok(query) => query,
                Err(Unasked::Said(said)) => return failed(said),
                Err(Unasked::Odd) => return failed(ODD),
            };
            let want = Relation::of(store, query.typ.typ);
            let search = |file: &File, info: &FileInfo, store: &Store| {
                local::search(file, info, store, &query, want)
            };
            for (uri, hits) in each_file(server, place, (package, checked), search)? {
                found.extend(hits.types.into_iter().map(|range| Location {
                    uri: uri.clone(),
                    range,
                }));
                let methods = hits.methods.into_iter();
                let methods = methods.map(|method| named(server, place, method));
                found.extend(methods.collect::<Result<Vec<_>, _>>()?);
            }
            let view = server.views.get_mut(place).ok_or_else(unchecked)?;
            if settled(view.typed.store_mut(), |store| {
                local::relates_to_error(store, query.typ, want)
            }) {
                found.push(error_location(server, place)?);
            }
        }
        Ok(found)
    }

    /// The places of the types or methods of the other packages that
    /// relate to `typ`, or of their methods with the id of `method`:
    /// gopls's search of its index.
    fn global<W>(
        &self,
        server: &mut Server<W>,
        place: usize,
        (typ, method): TypeOrMethod,
    ) -> Found {
        let mut found = Vec::new();
        for (_, pkg) in &self.global {
            let view = server.views.get_mut(place).ok_or_else(unchecked)?;
            let hits = settled(view.typed.store_mut(), |store| {
                let key = msets::info(store, typ);
                let want = Relation::of(store, typ);
                let id = method.and_then(|method| msets::method_id(store, method));
                msets::search(store, *pkg, &key, want, id)
            });
            for hit in hits {
                match hit {
                    Hit::Type(obj) => found.push(named(server, place, obj)?),
                    Hit::Method(obj) => found.extend(self.promoted(server, place, *pkg, obj)?),
                }
            }
        }
        Ok(found)
    }

    /// The place of the method `obj` that a type of the package `pkg`
    /// has. One promoted from another package is placed in the package
    /// with that path that is not built for a test, and has no place
    /// where that package does not declare it: gopls reports a bug.
    fn promoted<W>(
        &self,
        server: &Server<W>,
        place: usize,
        pkg: PkgId,
        obj: ObjId,
    ) -> Result<Option<Location>, ResponseError<'static>> {
        let view = server.views.get(place).ok_or_else(unchecked)?;
        let store = view.typed.store();
        let object = store.objects.get(obj).ok_or_else(unchecked)?;
        if object.pkg == Some(pkg) {
            return named(server, place, obj).map(Some);
        }
        let path = object.pkg.and_then(|pkg| store.packages.get(pkg));
        let path = path.map_or("", |pkg| store.names.get(pkg.path));
        let declaring = self.all.iter().find(|(package, _)| {
            package.for_test.as_str().is_empty() && package.pkg_path.as_str() == path
        });
        let placed = view.typed.place(object.pos);
        let declares = declaring
            .zip(placed)
            .is_some_and(|((package, _), placed)| package.compiled_go_files.contains(placed.uri));
        if !declares {
            return Ok(None);
        }
        named(server, place, obj).map(Some)
    }
}

/// The implementations of the type or method `obj`: gopls's
/// `implementationsMsets` with the direction of the relation taken
/// from the query type.
fn of_object<W: Write + Send>(server: &mut Server<W>, place: usize, obj: ObjId) -> Found {
    let search = plan(server, place, obj)?;
    let view = server.views.get_mut(place).ok_or_else(unchecked)?;
    let asked = type_or_method(view.typed.store(), obj)
        .ok_or_else(|| ResponseError::new(0, ODD.to_owned()))?;
    let empty = settled(view.typed.store_mut(), |store| {
        msets::info(store, asked.0).methods.is_empty()
    });
    if empty {
        // A type without methods has no answer: every type satisfies
        // `any`.
        return Ok(Vec::new());
    }
    let mut found = search.local(server, place)?;
    found.extend(search.global(server, place, asked)?);
    Ok(found)
}

/// The places of the types that implement or are implemented by the
/// type that the selection `params` name in their file, or of their
/// methods of the method named there, or of the functions or function
/// types its `func` or `(` is about, as JSON: gopls's
/// `golang.Implementation`. A file that is not a Go file has `null`.
///
/// # Errors
///
/// gopls's for a session without a view for the file, a file without
/// a package, a place outside the file, on no name or one that names
/// no type or method, and on a `(` of a call that is not dynamic, and
/// where a package to search is not checked here.
pub fn locations<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let asked = lookup::place(server, params)?;
    if asked.kind != Some(Kind::Go) {
        return Ok(String::new());
    }
    let (place, selection) = (asked.view, asked.selection);
    let (sought, held) = lookup::in_checked(server, &asked, |file, at| {
        implementation::asked(file, at.info, at.view.typed.store(), selection)
    })?;
    let sought = match sought {
        Read::Go(Some(sought)) => sought.or_else(refusal)?,
        Read::Go(None) => return failed(STUCK),
        Read::Other(_) => return Ok(String::new()),
        Read::Unread(error) => return failed(error),
    };
    let mut found = match sought {
        Asked::Funcs(sought) => of_funcs(server, place, &held, sought)?,
        Asked::Object(obj) => of_object(server, place, obj)?,
    };
    found.sort();
    found.dedup();
    Ok(written(&found))
}
