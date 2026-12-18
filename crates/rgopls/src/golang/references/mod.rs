//! The references to what a selection names: gopls's
//! `golang.References` (`internal/golang/references.go`) as far as
//! one file and what the checker found in it say.
//!
//! gopls looks in three steps, and each is one function here. It
//! finds what the selection names in the package of the file
//! ([`subject`]). It looks the declaration up again, by its file and
//! offset, in every package that has the file, and collects the
//! uses in the files of that package ([`declared`], [`uses`]). And
//! in the packages that import the declaring one it collects the
//! uses of whatever has the package path and the object path of the
//! subject ([`External`]), which is what its index of
//! cross-references holds (`internal/cache/xrefs`). Nothing passes
//! from one step to the next but text and offsets: each check of a
//! package has objects of its own.

use std::collections::HashMap;

use gocheck::FileInfo;
use gosyntax::ast::{Expr, Id, Ident, Node, Pos};
use gotypes::{ObjId, ObjKind, Store};
use protocol::{MapError, Range};

use super::File;
use super::find::{innermost, inspect};
use super::objectpath;
use super::objects::{self, is_method};

mod methods;

pub use methods::owned;

/// Why a place has no references.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lost {
    /// The selection is not in the file: gopls's error.
    Position(MapError),
    /// The place names no object: gopls's error, in its words.
    Missing(String),
    /// A node of a mended tree has no place in the file.
    Unplaced,
    /// An object was made for an instance of a generic type, whose
    /// path in its package is not built.
    Generic,
}

/// What a selection names, as the search for its references needs
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// Where it is declared, in the store's row of positions.
    pub pos: Pos,
    /// Whether it is an object of the scope of its package: only
    /// the packages that import that one can name it then.
    pub package_level: bool,
    /// Its name and its path in its package, if it is exported and
    /// has a path: what other packages find it by.
    pub path: Option<(String, String)>,
    /// The object itself when it is a method, whose search takes in
    /// the methods that correspond to it through interfaces.
    pub method: Option<ObjId>,
}

/// What the selection of a request names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    /// An object without a position, of the universe or of package
    /// `unsafe`, by its name.
    Builtin(String),
    /// Any other object.
    Object(Target),
}

/// The position at `offset` of a file.
fn pos(offset: usize) -> Pos {
    Pos::at(u32::try_from(offset).unwrap_or(u32::MAX))
}

/// The objects at the part from `start` up to `end` of `file`, with
/// the node that names them.
fn objects_at(
    file: &File,
    info: &FileInfo,
    (start, end): (usize, usize),
) -> Result<objects::Found, Lost> {
    let tree = file.tree();
    let path = innermost(tree, file.src().len(), pos(start), pos(end));
    objects::at(tree, info, &path).map_err(|missing| Lost::Missing(missing.words(file)))
}

/// What the selection `selection` in `file` names.
///
/// `info` is what the checker found in the file and `store` holds
/// its objects. Of the objects gopls's `objectsAt` finds there it is
/// the first: they differ in nothing that counts here.
///
/// # Errors
///
/// gopls's, when the selection is not in the file or names no
/// object, and [`Lost::Generic`].
pub fn subject(
    file: &File,
    info: &FileInfo,
    store: &Store,
    selection: Range,
) -> Result<Subject, Lost> {
    let part = file.mapper().range_offsets(selection);
    let (found, _) = objects_at(file, info, part.map_err(Lost::Position)?)?;
    let first = found.first().copied();
    let Some((id, object)) = first.and_then(|id| Some((id, store.objects.get(id)?))) else {
        return Err(Lost::Unplaced);
    };
    let name = store.names.get(object.name);
    if !object.pos.is_valid() {
        return Ok(Subject::Builtin(name.to_owned()));
    }
    let path = if store.names.is_exported(object.name) {
        objectpath::of(store, id).map_err(|_unbuilt| Lost::Generic)?
    } else {
        None
    };
    let scope = object
        .pkg
        .and_then(|pkg| Some(store.packages.get(pkg)?.scope));
    let in_scope = |scope| store.scopes.lookup(scope, object.name) == Some(id);
    Ok(Subject::Object(Target {
        pos: object.pos,
        package_level: scope.is_some_and(in_scope),
        path: path.map(|path| (name.to_owned(), path)),
        method: is_method(store, object).then_some(id),
    }))
}

/// What a file declares at an offset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declared {
    /// The objects: more than one for the name of a type switch,
    /// which declares a variable for each clause.
    pub objects: Vec<ObjId>,
    /// The name they share.
    pub name: String,
    /// Where the node is that names them: an identifier, or an
    /// import without a name.
    pub range: Range,
}

/// What `file` declares at `offset`.
///
/// `info` is what the checker found in the file and `store` holds
/// its objects. This is the second step of gopls's
/// `ordinaryReferences`, which finds the subject again in a package
/// of its file.
///
/// # Errors
///
/// gopls's, when the place names no object, and [`Lost::Unplaced`].
pub fn declared(
    file: &File,
    info: &FileInfo,
    store: &Store,
    offset: usize,
) -> Result<Declared, Lost> {
    let (found, node) = objects_at(file, info, (offset, offset))?;
    let tree = file.tree();
    let range = file.range(tree.pos(node), tree.end(node));
    let first = found.first().and_then(|&id| store.objects.get(id));
    let (Some(range), Some(first)) = (range, first) else {
        return Err(Lost::Unplaced);
    };
    Ok(Declared {
        name: store.names.get(first.name).to_owned(),
        objects: found,
        range,
    })
}

/// The object that `obj` was instantiated from, or itself: Go's
/// `Origin` of a variable or a function.
pub fn origin(store: &Store, obj: ObjId) -> ObjId {
    let kind = store.objects.get(obj).map(|object| object.kind);
    let Some(ObjKind::Var { origin, .. } | ObjKind::Func { origin, .. }) = kind else {
        return obj;
    };
    origin.unwrap_or(obj)
}

/// Shows `visit` every identifier of `file` that is written `name`
/// and uses an object, with that object.
fn each_use<V: FnMut(Ident, ObjId)>(file: &File, info: &FileInfo, name: &[u8], mut visit: V) {
    let tree = file.tree();
    let used = |id: Id<Ident>| {
        let ident = tree.get(id);
        let object = info.use_of(id).filter(|_| ident.name(file.src()) == name);
        Some((ident, object?))
    };
    inspect(tree, Node::File, |node| {
        if let Node::Expr(x) = node
            && let Expr::Ident(id) = x.kind()
            && let Some((ident, object)) = used(id)
        {
            visit(ident, object);
        }
        true
    });
}

/// Adds to `found` where `file` uses one of the objects that
/// `declared` holds or, for a method, a method that corresponds to it.
///
/// gopls's `localReferences` for one file of a package of the
/// declaring file; a method corresponds through interfaces.
///
/// # Errors
///
/// [`Lost::Unplaced`].
pub fn uses(
    file: &File,
    info: &FileInfo,
    store: &Store,
    declared: &Declared,
    found: &mut Vec<Range>,
) -> Result<(), Lost> {
    let targets: Vec<ObjId> = declared
        .objects
        .iter()
        .map(|&id| origin(store, id))
        .collect();
    let receivers = methods::receivers(store, &declared.objects);
    let mut unplaced = false;
    each_use(file, info, declared.name.as_bytes(), |ident, used| {
        if targets.contains(&origin(store, used)) || receivers.correspond(store, used) {
            let range = file.range(ident.pos, ident.end());
            unplaced |= range.is_none();
            found.extend(range);
        }
    });
    if unplaced {
        return Err(Lost::Unplaced);
    }
    Ok(())
}

/// What the packages that import a package find its objects by: a
/// name, which is exported, and the paths of the packages that
/// declare an object of that name with the paths of the objects in
/// them.
#[derive(Clone, Copy, Debug)]
pub struct Global<'a> {
    /// The name.
    pub name: &'a str,
    /// The path of each package and of an object in it.
    pub targets: &'a [[String; 2]],
}

/// The uses of objects in the files of one package that imports
/// their packages.
#[derive(Debug)]
pub struct External<'a> {
    /// The objects.
    global: Global<'a>,
    /// Whether each object met so far is one of them.
    known: HashMap<ObjId, bool>,
}

impl<'a> External<'a> {
    /// A search for `global` in the files of one package.
    #[must_use]
    pub fn new(global: Global<'a>) -> Self {
        Self {
            global,
            known: HashMap::new(),
        }
    }

    /// Whether `obj` is one looked for: an object of a package that
    /// declares one, with its path there.
    fn is(&mut self, store: &Store, obj: ObjId) -> Result<bool, Lost> {
        if let Some(&known) = self.known.get(&obj) {
            return Ok(known);
        }
        let object = store.objects.get(obj);
        let package = object.and_then(|object| store.packages.get(object.pkg?));
        let package = package.map_or("", |package| store.names.get(package.path));
        let mut sought = self.global.targets.iter();
        let is = if sought.any(|[path, _]| path == package) {
            let path = objectpath::of(store, obj).map_err(|_unbuilt| Lost::Generic)?;
            path.is_some_and(|path| {
                let found = |[at, object]: &[String; 2]| at == package && *object == path;
                self.global.targets.iter().any(found)
            })
        } else {
            false
        };
        self.known.insert(obj, is);
        Ok(is)
    }

    /// Adds to `found` where `file` uses an object looked for: the
    /// entries of gopls's index of cross-references for them. An
    /// identifier without a place in the file is left out, as in
    /// gopls.
    ///
    /// # Errors
    ///
    /// [`Lost::Generic`].
    pub fn uses(
        &mut self,
        file: &File,
        info: &FileInfo,
        store: &Store,
        found: &mut Vec<Range>,
    ) -> Result<(), Lost> {
        let mut used = Vec::new();
        each_use(file, info, self.global.name.as_bytes(), |ident, object| {
            used.push((ident, object));
        });
        for (ident, object) in used {
            // gopls names the use of a method of an instance by the
            // method it was made from, and nothing else by its origin.
            let object = match store.objects.get(object).map(|object| object.kind) {
                Some(ObjKind::Func {
                    origin: Some(origin),
                    ..
                }) => origin,
                _ => object,
            };
            if self.is(store, object)? {
                found.extend(file.range(ident.pos, ident.end()));
            }
        }
        Ok(())
    }
}
