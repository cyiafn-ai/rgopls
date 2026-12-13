//! The imports of a file: Go's `importPackage`, the import case of
//! `collectObjects` with `validatedImportPath`, the names that a file
//! and the package both declare, and `unusedImports`.

use std::collections::HashMap;
use std::fmt::Debug;

use gosyntax::ast::{BasicLit, Id, Ident, ImportSpec, Pos};
use gosyntax::literal::{quote, unquote_bytes};
use gosyntax::scanner::unicode_notation;
use gosyntax::token::is_exported;
use gotypes::{BuildMix, Name, ObjId, ObjKind, Object, PkgId, ScopeId, Store, new_package};
use gounicode::{is_print, is_space, lossy};

use crate::checker::Checker;
use crate::code::Code;
use crate::info::FileInfo;
use crate::report::{Span, at_obj, error, report, soft_error, span};
use crate::resolve::ident_text;
use crate::scope::{declare, redeclared};

/// Where the checker gets the packages that a file imports: Go's
/// `ImporterFrom`. A deep check goes on in another thread, so the
/// importer is shared between threads.
pub trait Importer: Debug + Sync {
    /// The package that a file in the directory `dir` imports as
    /// `path`. It must be in `store`, checked to its end.
    ///
    /// # Errors
    ///
    /// Why there is no such package. The checker reports `could not
    /// import` with these words and goes on with an empty package in
    /// its place.
    fn import(&self, store: &mut Store, path: &str, dir: &str) -> Result<PkgId, String>;
}

/// The package name of the dot import that put each name into the
/// scope of a file.
type Dots = HashMap<(ScopeId, Name), ObjId, BuildMix>;

/// What the checker keeps of the imports of a package.
#[derive(Debug, Default)]
pub struct Imports {
    /// The names of the imported packages, in the order of their
    /// specs: Go's `imports`.
    names: Vec<ObjId>,
    /// The packages that were imported, by path and directory: Go's
    /// `impMap`.
    loaded: HashMap<(String, String), PkgId>,
    /// Go's `dotImportMap`.
    dots: Dots,
    /// The packages that the files import, each once: what becomes
    /// Go's `Package.Imports`.
    packages: Vec<PkgId>,
}

impl Imports {
    /// The name of the dot import through which `name` is in the
    /// scope `scope` of a file, if it is.
    pub fn dot(&self, scope: ScopeId, name: Name) -> Option<ObjId> {
        if self.dots.is_empty() {
            return None;
        }
        self.dots.get(&(scope, name)).copied()
    }
}

/// The characters that no import path has, beside those that are not
/// graphic or are spaces: Go's `illegalChars`.
const ILLEGAL: &str = "!\"#$%&'()*,:;<=>?[\\]^{|}`\u{FFFD}";

/// The import path that the literal `written` is, or why it is none:
/// Go's `validatedImportPath`.
fn validated_import_path(written: &[u8]) -> Result<String, String> {
    let Ok(value) = unquote_bytes(written) else {
        return Err("invalid syntax".to_owned());
    };
    if value.is_empty() {
        return Err("empty string".to_owned());
    }
    let path = lossy(&value);
    let illegal = |ch: &char| !is_print(*ch) || is_space(*ch) || ILLEGAL.contains(*ch);
    path.chars().find(illegal).map_or_else(
        || Ok(path.to_string()),
        |ch| Err(format!("invalid character {}", unicode_notation(ch))),
    )
}

/// The name of a package that stands for one at `path` that could
/// not be imported: the last element of the path, as Go guesses it.
fn guessed_name(path: &str) -> &str {
    let path = path.strip_suffix('/').unwrap_or(path);
    path.rsplit('/').next().unwrap_or(path)
}

/// The package that the path `path` names for a file in `dir`, with
/// Go's error at the literal `at` and an empty package for one that
/// could not be imported: Go's `importPackage`. None for a package
/// that the importer gave before it was checked to its end.
fn import_package(
    check: &mut Checker<'_>,
    at: Id<BasicLit>,
    (path, dir): (&str, &str),
) -> Option<PkgId> {
    let key = (path.to_owned(), dir.to_owned());
    if let Some(&imp) = check.imports.loaded.get(&key) {
        return Some(imp);
    }
    let found = check.conf.importer.map_or_else(
        || Err("Config.Importer not installed".to_owned()),
        |importer| importer.import(check.store, path, dir),
    );
    // An importer may have checked the package just now, and the end
    // of a check leaves the types told of no file: the next
    // declaration that is entered tells them again.
    check.told = usize::MAX;
    let named = found.and_then(|imp| {
        let name = check.store.packages.get(imp).map(|imp| imp.name);
        let name = check.store.names.get(name.unwrap_or(Name::EMPTY));
        if name == "_" || name.is_empty() {
            Err(format!("invalid package name: {}", quote(name)))
        } else {
            Ok(imp)
        }
    });
    let imp = named.unwrap_or_else(|why| {
        let msg = format!("could not import {path} ({why})");
        error(check, span(check, at), Code::BrokenImport, msg);
        let imp = new_package(check.store, path, guessed_name(path));
        if let Some(package) = check.store.packages.get_mut(imp) {
            package.fake = true;
        }
        imp
    });
    let package = check.store.packages.get(imp)?;
    (package.complete || package.fake).then(|| {
        check.imports.loaded.insert(key, imp);
        imp
    })
}

/// Imports the package of the spec `id` and declares its name in the
/// scope `scope` of the file, whose imports are looked for in `dir`:
/// the import case of Go's `collectObjects`.
pub fn import_spec(check: &mut Checker<'_>, id: Id<ImportSpec>, (scope, dir): (ScopeId, &str)) {
    let tree = check.tree();
    let spec: ImportSpec = tree.get(id);
    let written = tree.get(spec.path).value(check.src());
    if written.is_empty() {
        // The parser has reported the path that is missing.
        return;
    }
    let path = match validated_import_path(&written) {
        Ok(path) => path,
        Err(why) => {
            let msg = format!("invalid import path ({why})");
            return error(check, span(check, spec.path), Code::BadImportPath, msg);
        }
    };
    let Some(imp) = import_package(check, spec.path, (&path, dir)) else {
        return;
    };
    let name = match spec.name {
        Some(name) => check.store.names.intern(ident_text(check, name)),
        None => check
            .store
            .packages
            .get(imp)
            .map_or(Name::EMPTY, |imp| imp.name),
    };
    if check.store.names.get(name) == "init" {
        let msg = "cannot import package as init - init must be a func".to_owned();
        return error(check, span(check, id), Code::InvalidInitDecl, msg);
    }
    if !check.imports.packages.contains(&imp) {
        check.imports.packages.push(imp);
    }
    let pos = span(check, id).pos;
    let pkg_name = Object::pkg_name(pos, Some(check.pkg), name, imp);
    let pkg_name = check.store.objects.push(pkg_name);
    if let Some(info) = check.found() {
        if let Some(name) = spec.name {
            info.record_def(name, Some(pkg_name));
        }
        info.record_import(tree, id, pkg_name);
    }
    if check.store.packages.get(imp).is_some_and(|imp| imp.fake) {
        // Nothing is found in such a package, so nothing uses it.
        check.used.insert(pkg_name);
    }
    check.imports.names.push(pkg_name);
    match spec.name {
        Some(dot) if check.store.names.get(name) == "." => {
            dot_import(check, scope, (dot, pkg_name), imp);
        }
        Some(_) | None => declare(check, scope, None, pkg_name, Pos::NONE),
    }
}

/// Puts the exported objects of the package `imp` into the scope
/// `scope` of the file, for the import `pkg_name` whose name is the
/// dot `dot`. A name that the scope has is reported at the dot.
///
/// Go reads the objects from a map, in no order. Here they come in
/// the order of their names.
fn dot_import(
    check: &mut Checker<'_>,
    scope: ScopeId,
    (dot, pkg_name): (Id<Ident>, ObjId),
    imp: PkgId,
) {
    let store = &*check.store;
    let from = store.packages.get(imp).map(|imp| imp.scope);
    let objects = from.into_iter().flat_map(|from| store.scopes.objects(from));
    let named = |obj: ObjId| Some((store.objects.get(obj)?.name, obj));
    let mut exported: Vec<(Name, ObjId)> = objects
        .filter_map(named)
        .filter(|&(name, _)| is_exported(store.names.get(name)))
        .collect();
    exported.sort_unstable_by_key(|&(name, _)| store.names.get(name));
    for (name, obj) in exported {
        if let Some(alt) = check.store.scopes.insert(scope, name, obj) {
            redeclared(check, span(check, dot), (alt, alt), " in this block");
        } else {
            check.imports.dots.insert((scope, name), pkg_name);
        }
    }
}

/// How Go writes the package `pkg` in a message: the `String` of its
/// `Package`.
fn package_text(store: &Store, pkg: Option<PkgId>) -> String {
    let package = pkg.and_then(|pkg| store.packages.get(pkg));
    let (name, path) = package.map_or((Name::EMPTY, Name::EMPTY), |pkg| (pkg.name, pkg.path));
    format!(
        "package {} ({})",
        store.names.get(name),
        quote(store.names.get(path))
    )
}

/// A name that a file and the package both declare: where the object
/// of the package is, the error, and where the import is.
type Clash = (Span, String, Span);

/// The clash of the object `obj` of the scope of a file with the
/// object of the package that has its name, if there is one.
fn clash(check: &Checker<'_>, obj: ObjId) -> Option<Clash> {
    let store = &*check.store;
    let object = store.objects.get(obj)?;
    let alt = store.scopes.lookup(check.scope, object.name)?;
    let name = store.names.get(object.name);
    let msg = if let ObjKind::PkgName { imported } = object.kind {
        let imported = package_text(store, Some(imported));
        format!("{name} already declared through import of {imported}")
    } else {
        let from = package_text(store, object.pkg);
        format!("{name} already declared through dot-import of {from}")
    };
    Some((at_obj(check, alt), msg, at_obj(check, obj)))
}

/// Reports the names that the scope of a file has and the scope of
/// the package has too, and gives the package the list of what its
/// files import: the end of the file loop of Go's `collectObjects`.
///
/// Go reads the names of a file from a map, in no order. Here the
/// errors come in the order of the objects of the package, then of
/// their words, then of the imports.
pub fn close_imports(check: &mut Checker<'_>) {
    let imports = std::mem::take(&mut check.imports.packages);
    if let Some(package) = check.store.packages.get_mut(check.pkg) {
        package.imports = imports.into_boxed_slice();
    }
    if check.imports.names.is_empty() {
        return;
    }
    let scopes = check.info.iter().filter_map(FileInfo::scope);
    let objects = scopes.flat_map(|scope| check.store.scopes.objects(scope));
    let mut clashes: Vec<Clash> = objects.filter_map(|obj| clash(check, obj)).collect();
    clashes.sort_by(|a, b| (a.0.pos, &a.1, a.2.pos).cmp(&(b.0.pos, &b.1, b.2.pos)));
    for (at, msg, import) in clashes {
        let name = msg.split(' ').next().unwrap_or_default();
        let mut parts = vec![(at, msg.clone())];
        if import.pos.is_valid() {
            parts.push((import, format!("other declaration of {name}")));
        }
        report(check, Code::DuplicateDecl, false, &parts);
    }
}

/// Reports each import that nothing uses: Go's `unusedImports`.
pub fn unused_imports(check: &mut Checker<'_>) {
    // Without the bodies most uses are not seen.
    if check.conf.ignore_func_bodies {
        return;
    }
    for at in 0..check.imports.names.len() {
        let Some(&obj) = check.imports.names.get(at) else {
            return;
        };
        let store = &*check.store;
        let Some(object) = store.objects.get(obj) else {
            continue;
        };
        let name = store.names.get(object.name);
        if name == "_" || check.used.contains(&obj) {
            continue;
        }
        let ObjKind::PkgName { imported } = object.kind else {
            continue;
        };
        let path = store.packages.get(imported).map(|imp| imp.path);
        let path = store.names.get(path.unwrap_or(Name::EMPTY));
        let last = path.rsplit('/').next().unwrap_or(path);
        let quoted = quote(path);
        let msg = if name == "." || name == last {
            format!("{quoted} imported and not used")
        } else {
            format!("{quoted} imported as {name} and not used")
        };
        soft_error(check, at_obj(check, obj), Code::UnusedImport, msg);
    }
}
