//! The renaming of a package at the name of its package clause:
//! gopls's `Rename` there, which moves the files of the package to
//! the directory of its new name or path (`checkPackageRename`,
//! `renamePackage`), with the edits of its package clauses, of the
//! imports of it and of the `replace` lines that name its directory.

mod check;
mod clauses;
mod files;

use std::io::Write;
use std::sync::Arc;

use jsonrpc::{Reply, ResponseError};

use self::clauses::{Edited, Renaming, declared};
use super::super::location::{self, failed};
use super::super::lookup;
use super::super::packages::between;
use super::super::server::Server;
use super::unchecked;
use super::written::{Changes, written_changes};
use crate::settings::Flag;

/// The edits in `edited` by file, each file's sorted and each once:
/// those by their offsets in the text as read, mapped with that text,
/// with those of the checked importers.
fn settled<W>(server: &Server<W>, edited: Edited) -> Result<Changes, ResponseError<'static>> {
    let mut changes = edited.pending.settled(server)?;
    for (uri, edits) in edited.texts {
        let ranges = lookup::with_text(server, &uri, |text, lines| {
            let mapper = location::mapper(text, lines);
            let ranges = edits.into_iter().map(|(start, end, new)| {
                let range = mapper.offset_range(start, end);
                range
                    .map(|range| (range, new))
                    .map_err(|error| error.to_string())
            });
            ranges.collect::<Result<Vec<_>, String>>()
        });
        changes
            .entry(uri)
            .or_default()
            .extend(ranges.and_then(|ranges| ranges).or_else(failed)?);
    }
    for edits in changes.values_mut() {
        edits.sort();
        edits.dedup();
    }
    Ok(changes)
}

/// The renaming to `new` of the package of the file `uri`, at the name
/// of its package clause, in the view at `place`: `new` is a name,
/// which moves the package beside its directory, or a package path
/// in its module.
pub(super) fn renamed<W: Write + Send>(
    server: &mut Server<W>,
    place: usize,
    uri: &str,
    new: &str,
) -> Reply {
    let view = server.views.get(place).ok_or_else(unchecked)?;
    let narrowest = view
        .packages
        .variants(uri)
        .into_iter()
        .find(|package| !between(package));
    let Some(package) = narrowest.map(Arc::clone) else {
        return failed(format!("no package metadata for file {uri}"));
    };
    let moves = view.folder.settings.flag(Flag::RENAME_MOVES_SUBPACKAGES);
    let dir = protocol::dir_path(uri).map_err(|error| ResponseError::new(0, error.to_string()))?;
    let moving = check::moving(&package, &dir, new, moves).or_else(failed)?;
    let mut edited = Edited::default();
    let renaming = Renaming {
        place,
        moving: &moving,
        moves,
    };
    declared(server, &renaming, &package, &mut edited)?;
    let view = server.views.get(place).ok_or_else(unchecked)?;
    files::mod_files(server, view, (&dir, &moving.dir), moves, &mut edited).or_else(failed)?;
    let changes = settled(server, edited)?;
    let operations = files::operations(&dir, &moving.dir, moves).or_else(failed)?;
    Ok(written_changes(server, &changes, &operations))
}
