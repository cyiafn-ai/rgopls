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

/// The text of the id that a key stands for.
fn text(store: &Store, key: [Name; 2]) -> String {
    let [path, name] = key.map(|part| store.names.get(part));
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}.{name}")
    }
}

/// Whether two objects have one id, as Go compares `a.Id() == b.Id()`.
#[must_use]
pub fn same_id(store: &Store, a: ObjId, b: ObjId) -> bool {
    let key = |obj| key(store, store.objects.get(obj));
    let ((first, dotted), (second, also)) = (key(a), key(b));
    first == second || ((dotted || also) && text(store, first) == text(store, second))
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
pub struct Ids {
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
        let earlier = self.keys.items().len();
        if !self.keys.insert(key) {
            return false;
        }
        self.dotted |= dotted;
        if !self.dotted {
            return true;
        }
        let new = text(store, key);
        let mut earlier = self.keys.items().iter().take(earlier);
        earlier.all(|&key| text(store, key) != new)
    }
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
