//! The widening of a search for references to an exported method:
//! gopls's `expandMethodSearch`. Each type of the user's own packages
//! whose method set relates to that of the method's receiver through
//! interfaces adds its method of that name to what the search looks
//! for, and its package to where.

use std::io::Write;

use gotypes::{ObjId, settled};
use jsonrpc::ResponseError;

use super::checking;
use super::references::unchecked;
use super::server::Server;
use crate::golang::implementation::msets::{self, Hit};
use crate::golang::implementation::{Relation, type_or_method};
use crate::golang::objectpath;
use crate::golang::references::origin;
use crate::metadata::Id;

/// What the widening adds to a search.
#[derive(Debug, Default)]
pub struct Widened {
    /// The packages that declare a type with a method that
    /// corresponds, which are searched as gopls searches the package
    /// of the declaration, and whose importers are searched too.
    pub packages: Vec<Id>,
    /// The path of the package and of the object of each method that
    /// corresponds.
    pub targets: Vec<[String; 2]>,
}

/// The packages and methods that correspond to the method `method`
/// in the user's own packages of the view at `place`, each package
/// checked.
///
/// # Errors
///
/// [`checking::UNCHECKED`] where a package is not checked here.
pub fn widen<W: Write>(
    server: &mut Server<W>,
    place: usize,
    method: ObjId,
) -> Result<Widened, ResponseError<'static>> {
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let ids: Vec<Id> = view
        .packages
        .workspace
        .iter()
        .map(|(id, _)| id.clone())
        .collect();
    let Some((typ, _)) = type_or_method(view.typed.store(), method) else {
        return Ok(Widened::default());
    };
    let mut widened = Widened::default();
    for id in ids {
        let pkg = checking::pkg_of(server, place, &id).ok_or_else(unchecked)?;
        let view = server.views.get_mut(place).ok_or_else(unchecked)?;
        let store = view.typed.store_mut();
        let hits = settled(store, |store| {
            let key = msets::info(store, typ);
            if key.methods.is_empty() {
                // An ill-typed receiver whose fields and methods
                // clash has no method set: gopls takes it as it is.
                return Vec::new();
            }
            let id = msets::method_id(store, method);
            msets::search(store, pkg, &key, Relation::EITHER, id)
        });
        if hits.is_empty() {
            continue;
        }
        widened.packages.push(id);
        let store = view.typed.store();
        for hit in hits {
            let Hit::Method(obj) = hit else {
                continue;
            };
            let obj = origin(store, obj);
            let object = store.objects.get(obj);
            let package = object.and_then(|object| store.packages.get(object.pkg?));
            let path = objectpath::of(store, obj).ok().flatten();
            // `Error` of `error` has no package and no path.
            if let Some((package, path)) = package.zip(path) {
                add(
                    &mut widened.targets,
                    [store.names.get(package.path).to_owned(), path],
                );
            }
        }
    }
    Ok(widened)
}

/// Adds `target`, a package path and an object path, to `targets`
/// unless it is there.
pub fn add(targets: &mut Vec<[String; 2]>, target: [String; 2]) {
    if !targets.contains(&target) {
        targets.push(target);
    }
}
