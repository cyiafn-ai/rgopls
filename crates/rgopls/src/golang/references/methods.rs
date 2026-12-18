//! The part of gopls's `localReferences` that only a search for a
//! method has: the methods that correspond to it through interfaces,
//! and the uses of the methods that its search takes in, in a package
//! that declares one.

use gocheck::FileInfo;
use gotypes::{ObjId, PkgId, Store};
use protocol::Range;

use super::super::File;
use super::super::implementation::local::implements;
use super::super::implementation::msets::{Ensured, ensure_pointer};
use super::super::implementation::type_or_method;
use super::super::objectpath;
use super::{each_use, origin};

/// The receivers of the methods among some objects, each a pointer to
/// a defined type that is no interface: gopls's `effectiveReceiver`.
#[derive(Debug)]
pub struct Receivers(Vec<Ensured>);

/// The receiver of `obj` if it is a method.
fn receiver(store: &Store, obj: ObjId) -> Option<Ensured> {
    let (typ, method) = type_or_method(store, obj)?;
    method.map(|_| ensure_pointer(store, typ))
}

/// The receivers of the methods among `objects`.
#[must_use]
pub fn receivers(store: &Store, objects: &[ObjId]) -> Receivers {
    Receivers(
        objects
            .iter()
            .filter_map(|&obj| receiver(store, obj))
            .collect(),
    )
}

impl Receivers {
    /// Whether `used`, a method of the name of those looked for,
    /// corresponds to one of them: its receiver implements theirs or
    /// theirs its.
    #[must_use]
    pub fn correspond(&self, store: &Store, used: ObjId) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let Some(other) = receiver(store, used) else {
            return false;
        };
        self.0
            .iter()
            .any(|&mine| implements(store, other, mine) || implements(store, mine, other))
    }
}

/// Adds to `found` where `file` uses an object of the package `pkg`
/// whose path there is one of `paths`, by its name `name`.
///
/// gopls's `localReferences` without corresponding methods in a
/// package that declares a method that corresponds to the one looked
/// for.
pub fn owned(
    (file, info, store): (&File, &FileInfo, &Store),
    pkg: PkgId,
    name: &str,
    paths: &[&str],
    found: &mut Vec<Range>,
) {
    each_use(file, info, name.as_bytes(), |ident, used| {
        let used = origin(store, used);
        let ours = store
            .objects
            .get(used)
            .is_some_and(|object| object.pkg == Some(pkg));
        let path = || objectpath::of(store, used).ok().flatten();
        if ours && path().is_some_and(|path| paths.contains(&path.as_str())) {
            found.extend(file.range(ident.pos, ident.end()));
        }
    });
}
