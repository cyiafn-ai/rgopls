//! What tells two objects of one name apart, without the text of Go's
//! `Id`: two numbers, compared as texts only where a name has a dot.

use std::cmp::Ordering;

use gosyntax::token::is_exported;

use crate::declare::{name, path};
use crate::id::{ObjId, PkgId};
use crate::names::Name;
use crate::nesting::Nesting;
use crate::object::Object;
use crate::store::Store;

/// The path and the name that Go's `Id` joins, and whether the name has a
/// dot.
///
/// An exported name has the empty path, and no package and the empty
/// path are both `_`. Two keys are one id if they are equal. Two that
/// differ can still be one id, but only if a name has a dot.
fn key(store: &Store, object: Option<&Object>) -> ([Name; 2], bool) {
    let name = object.map_or(Name::EMPTY, |object| object.name);
    let path = if store.names.is_exported(name) {
        Name::EMPTY
    } else {
        let pkg = object.and_then(|object| store.packages.get(object.pkg?));
        pkg.map_or(Name::BLANK, |pkg| pkg.path.max(Name::BLANK))
    };
    ([path, name], store.names.has_dot(name))
}

/// The bytes of the id that a key stands for: the name where the path
/// is empty, else the path, a dot and the name.
fn spelling(store: &Store, key: [Name; 2]) -> impl Iterator<Item = u8> {
    let [path, name] = key.map(|part| store.names.get(part));
    let dot = if path.is_empty() { "" } else { "." };
    path.bytes().chain(dot.bytes()).chain(name.bytes())
}

/// Whether two objects have one id, as Go compares `a.Id() == b.Id()`.
///
/// One name of one package, or one exported name, is one id, and that
/// is all that goes into a caller. The rest is asked in `same_keys`.
#[must_use]
#[inline]
pub fn same_id(store: &Store, a: ObjId, b: ObjId) -> bool {
    let (first, second) = (store.objects.get(a), store.objects.get(b));
    let alike = |(first, second): (&Object, &Object)| {
        first.name == second.name
            && (first.pkg == second.pkg || store.names.is_exported(first.name))
    };
    first.zip(second).is_some_and(alike) || same_keys(store, first, second)
}

/// Whether two objects that differ in name or package have one id.
#[inline(never)]
fn same_keys(store: &Store, a: Option<&Object>, b: Option<&Object>) -> bool {
    let ((first, dotted), (second, also)) = (key(store, a), key(store, b));
    first == second || ((dotted || also) && spelling(store, first).eq(spelling(store, second)))
}

/// Whether two packages are the same for Go's `samePkg`: both none, or
/// both of one path.
#[must_use]
pub fn same_pkg(store: &Store, a: Option<PkgId>, b: Option<PkgId>) -> bool {
    let path = |pkg| store.packages.get(pkg).map(|pkg| pkg.path);
    a.map(path) == b.map(path)
}

/// The objects that were met, to tell when one has the id of an earlier
/// one: Go's `objset`.
#[derive(Debug)]
pub struct Ids {
    /// The ids so far.
    keys: Nesting<[Name; 2]>,
    /// Whether a name had a dot. Only then can two keys be one id.
    dotted: bool,
}

impl Ids {
    /// No object, with room for `room`.
    #[must_use]
    pub fn with_room(room: usize) -> Self {
        Self {
            keys: Nesting::with_room(room),
            dotted: false,
        }
    }

    /// Enters an object and says whether no earlier one has its id.
    pub fn insert(&mut self, store: &Store, object: Option<&Object>) -> bool {
        let (key, dotted) = key(store, object);
        let new = !self.keys.has(key) && self.spelled(store, key, dotted).is_none();
        if new {
            self.enter(key, dotted);
        }
        new
    }

    /// The place of the id of an object among the ids that were entered,
    /// in the order they came. A new id is entered and has the next
    /// place.
    pub fn place(&mut self, store: &Store, object: Option<&Object>) -> usize {
        let (key, dotted) = key(store, object);
        let known = self.keys.position(key);
        known
            .or_else(|| self.spelled(store, key, dotted))
            .unwrap_or_else(|| {
                self.enter(key, dotted);
                self.keys.items().len() - 1
            })
    }

    /// The place of an entered key that is another key and the same id
    /// as `key`, which can be only where a name has a dot.
    fn spelled(&self, store: &Store, key: [Name; 2], dotted: bool) -> Option<usize> {
        if self.dotted || dotted {
            self.same_text(store, key)
        } else {
            None
        }
    }

    /// The place of an entered key that spells the id of `key`. Kept out
    /// of [`Ids::spelled`], which is two flags without it.
    #[inline(never)]
    fn same_text(&self, store: &Store, key: [Name; 2]) -> Option<usize> {
        let mut earlier = self.keys.items().iter();
        earlier.position(|&other| spelling(store, other).eq(spelling(store, key)))
    }

    /// Enters a key that is the id of no earlier one.
    fn enter(&mut self, key: [Name; 2], dotted: bool) {
        self.dotted |= dotted;
        self.keys.push(key);
    }
}

/// The bytes of Go's `Id` of an object.
fn id_bytes(store: &Store, obj: ObjId) -> impl Iterator<Item = u8> {
    spelling(store, key(store, store.objects.get(obj)).0)
}

/// The order of the ids of two objects as texts, which is how Go sorts
/// a method set.
#[must_use]
pub fn by_id(store: &Store, a: ObjId, b: ObjId) -> Ordering {
    let [(first, _), (second, _)] = [a, b].map(|obj| key(store, store.objects.get(obj)));
    let ([path, name], [other_path, other_name]) = (first, second);
    if path == other_path {
        // Most ids of a set are exported or of one package.
        store.names.get(name).cmp(store.names.get(other_name))
    } else {
        spelling(store, first).cmp(spelling(store, second))
    }
}

/// How the id of an object compares with an id as a text.
#[must_use]
pub fn id_against(store: &Store, obj: ObjId, id: &str) -> Ordering {
    id_bytes(store, obj).cmp(id.bytes())
}

/// Keeps the first item of each id and drops the others.
pub fn distinct<T, F: Fn(&T) -> ObjId>(store: &Store, items: &mut Vec<T>, obj: F) {
    let mut met = Ids::with_room(items.len());
    items.retain(|item| met.insert(store, store.objects.get(obj(item))));
}

/// The order of Go's `object.cmp`: exported names first, then by name,
/// then by the path of the package.
#[must_use]
pub fn order(store: &Store, a: ObjId, b: ObjId) -> Ordering {
    let key = |obj: ObjId| {
        let text = name(store, obj);
        let exported = is_exported(text);
        let pkg = store.objects.get(obj).and_then(|object| object.pkg);
        let path = if exported {
            ""
        } else {
            pkg.map_or("", |pkg| path(store, pkg))
        };
        (!exported, text, path)
    };
    key(a).cmp(&key(b))
}

/// Whether two unexported objects of one name are next to each other in
/// a list in the order of [`order`] and one has no package: Go's order
/// reads the path of both packages and panics.
pub fn unordered<T, F: Fn(&T) -> ObjId>(store: &Store, items: &[T], obj: F) -> bool {
    items
        .iter()
        .zip(items.iter().skip(1))
        .any(|(first, second)| {
            let (first, second) = (obj(first), obj(second));
            let pair = store.objects.get(first).zip(store.objects.get(second));
            pair.is_some_and(|(a, b)| {
                let exported = store.names.is_exported(a.name);
                first != second
                    && a.name == b.name
                    && !exported
                    && (a.pkg.is_none() || b.pkg.is_none())
            })
        })
}
