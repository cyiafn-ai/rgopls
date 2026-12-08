//! Packages, scopes and what is declared in them: the functions of Go's
//! `Package` and `Scope` that touch more than one arena.

use gosyntax::ast::Pos;
use gosyntax::token::is_exported;

use crate::id::{ObjId, PkgId, ScopeId};
use crate::names::Name;
use crate::package::Package;
use crate::store::Store;

/// Adds the package `name` at the import path `path`, as Go's
/// `NewPackage`. Its scope is inside the universe.
pub fn new_package(store: &mut Store, path: &str, name: &str) -> PkgId {
    let universe = store.universe.scope;
    let scope = store.scopes.push(Some(universe), [Pos::NONE; 2], false);
    let package = Package {
        path: store.names.intern(path),
        name: store.names.intern(name),
        scope,
        imports: Box::default(),
        complete: false,
        fake: false,
        go_version: Name::EMPTY,
    };
    store.packages.push(package)
}

/// Adds a scope inside `parent`, as Go's `NewScope`. Every parent but the
/// universe lists it among its children.
pub fn new_scope(store: &mut Store, parent: Option<ScopeId>, extent: [Pos; 2]) -> ScopeId {
    let listed = parent != Some(store.universe.scope);
    store.scopes.push(parent, extent, listed)
}

/// Declares `obj` in `scope` under its name, as Go's `Scope.Insert`. When
/// the name is taken nothing changes and the answer is the object that has
/// it. An object that had no parent has `scope` for one afterwards.
pub fn insert(store: &mut Store, scope: ScopeId, obj: ObjId) -> Option<ObjId> {
    let name = store.objects.get(obj)?.name;
    if let Some(taken) = store.scopes.insert(scope, name, obj) {
        return Some(taken);
    }
    if let Some(object) = store.objects.get_mut(obj)
        && object.parent.is_none()
    {
        object.parent = Some(scope);
    }
    None
}

/// The object `name` stands for at `pos` in `scope`, and the scope that
/// declares it, as Go's `Scope.LookupParent`.
///
/// It is the object of the nearest scope outwards that has the name and
/// shows it at `pos`. Without a valid `pos` every object is visible.
#[must_use]
pub fn lookup_parent(
    store: &Store,
    scope: ScopeId,
    name: Name,
    pos: Pos,
) -> Option<(ScopeId, ObjId)> {
    let mut at = Some(scope);
    while let Some(id) = at {
        let scope = store.scopes.get(id)?;
        // Most scopes of blocks declare nothing: they cost no search.
        if !scope.is_empty()
            && let Some(obj) = store.scopes.lookup(id, name)
            && (!pos.is_valid() || visible(store, obj, pos))
        {
            return Some((id, obj));
        }
        at = scope.parent();
    }
    None
}

/// Whether `obj` can be seen at `pos` in the scope that declares it.
fn visible(store: &Store, obj: ObjId, pos: Pos) -> bool {
    store
        .objects
        .get(obj)
        .is_some_and(|object| object.scope_pos <= pos)
}

/// The innermost scope that contains `pos`, from `scope` inwards, as Go's
/// `Scope.Innermost`. The scope of a package has no extent of its own: the
/// search goes through the scopes of its files.
#[must_use]
pub fn innermost(store: &Store, scope: ScopeId, pos: Pos) -> Option<ScopeId> {
    let parent = store.scopes.get(scope)?.parent();
    if parent == Some(store.universe.scope) {
        let mut files = store.scopes.children(scope);
        if let Some(inner) = files.find_map(|file| within(store, file, pos)) {
            return Some(inner);
        }
    }
    within(store, scope, pos)
}

/// The innermost scope that contains `pos`, from `scope` inwards, if
/// `scope` contains it.
fn within(store: &Store, scope: ScopeId, pos: Pos) -> Option<ScopeId> {
    if !store.scopes.contains(scope, pos) {
        return None;
    }
    let mut innermost = scope;
    while let Some(child) = store
        .scopes
        .children(innermost)
        .find(|&child| store.scopes.contains(child, pos))
    {
        innermost = child;
    }
    Some(innermost)
}

/// The names declared in `scope`, sorted, as Go's `Scope.Names`.
#[must_use]
pub fn names(store: &Store, scope: ScopeId) -> Vec<&str> {
    let objects = store.scopes.objects(scope);
    let mut names: Vec<&str> = objects.map(|obj| name(store, obj)).collect();
    names.sort_unstable();
    names
}

/// The name of `obj`, as Go's `Object.Name`.
#[must_use]
pub fn name(store: &Store, obj: ObjId) -> &str {
    let name = store
        .objects
        .get(obj)
        .map_or(Name::EMPTY, |object| object.name);
    store.names.get(name)
}

/// The import path of `pkg`, as Go's `Package.Path`.
#[must_use]
pub fn path(store: &Store, pkg: PkgId) -> &str {
    let path = store.packages.get(pkg).map_or(Name::EMPTY, |pkg| pkg.path);
    store.names.get(path)
}

/// What tells two objects of one name apart, as Go's `Id`: the name of an
/// exported object, and otherwise the path of the package and the name.
#[must_use]
pub fn id(store: &Store, pkg: Option<PkgId>, name: &str) -> String {
    if is_exported(name) {
        return name.to_owned();
    }
    let path = pkg
        .map(|pkg| path(store, pkg))
        .filter(|path| !path.is_empty());
    format!("{}.{name}", path.unwrap_or("_"))
}
