//! The renaming of an object that other packages can name: gopls's
//! `typeCheckReverseDependencies` and `renameExported`.

use std::collections::BTreeSet;
use std::io::Write;
use std::sync::Arc;

use jsonrpc::ResponseError;

use super::super::dependents;
use super::super::diagnose;
use super::super::location::failed;
use super::super::packages::between;
use super::super::server::Server;
use super::written::{Changes, Pending, conflicted};
use super::{Files, ODD, refused, unchecked};
use crate::golang::rename::{self, Across, Global, Refusal, Target};
use crate::metadata;

/// The packages a renaming of `global` in the view at `place` goes
/// through, each after those it imports: every package of the file
/// that declares it and those that import one of them, directly or,
/// where `global` says so, through others, but for the packages
/// between a test and the package under test.
fn packages<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    global: &Global,
) -> Result<Vec<Arc<metadata::Package>>, ResponseError<'static>> {
    // gopls asks for the packages that a change made stale before it
    // looks for those that import one.
    diagnose::await_loaded(server, place);
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let Some(placed) = view.typed.place(global.pos) else {
        return failed(ODD);
    };
    let packages = &view.packages;
    let variants = packages.variants(placed.uri.as_str());
    let mut scope = BTreeSet::new();
    for variant in &variants {
        scope.insert(&variant.id);
        dependents::reverse(packages, &variant.id, global.transitive, &mut scope);
    }
    scope.retain(|id| {
        let package = packages.graph.package(id.as_str());
        !package.is_some_and(|package| between(package))
    });
    Ok(dependents::imports_first(packages, &scope))
}

/// Adds to `targets` those of `more` that it does not hold.
fn add(targets: &mut Vec<Target>, more: Vec<Target>) {
    for target in more {
        if !targets.contains(&target) {
            targets.push(target);
        }
    }
}

/// The renaming of `global` to `new` in the view at `place`: in each
/// package that can name it, one after the other, with the objects
/// that each takes along for the packages after it. It stops at the
/// first package with a conflict.
pub(super) fn renamed<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    global: &Global,
    new: &str,
) -> Result<Changes, ResponseError<'static>> {
    let mut targets: Vec<Target> = vec![global.target.clone()];
    let mut pending = Pending::default();
    for package in packages(server, place, global)? {
        let files = Files::checked(server, place, &package)?;
        let view = server.views.get(place).ok_or_else(unchecked)?;
        let units = files.units();
        let package = files.package(&units, view.typed.store());
        let across = rename::across(&package, &targets, new);
        match across.or_else(|unbuilt| refused(Refusal::Unbuilt(unbuilt)))? {
            Across::Edits(edits, more) => {
                pending.add(&files, edits)?;
                add(&mut targets, more);
            }
            Across::Conflicts(conflicts) => return failed(conflicted(server, place, &conflicts)),
        }
    }
    pending.settled(server)
}
