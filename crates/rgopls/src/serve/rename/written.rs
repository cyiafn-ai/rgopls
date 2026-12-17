//! What the renaming requests write: the range and placeholder of a
//! `prepareRename`, the edits of a `rename` by file, and the lines of
//! its conflicts.

use std::collections::BTreeMap;
use std::sync::Arc;

use jsonrpc::ResponseError;
use protocol::Range;

use super::super::diagnostics::write_range;
use super::super::location;
use super::super::lookup;
use super::super::overlay::Overlay;
use super::super::server::Server;
use super::{Files, unchecked};
use crate::golang::File;
use crate::golang::rename::{Conflict, Edit, Prepared};

/// `prepared` as the JSON of gopls's `PrepareRenamePlaceholder`.
pub(super) fn written_prepared(prepared: &Prepared) -> String {
    let mut out = String::from("{\"range\":");
    write_range(&mut out, prepared.range);
    out.push_str(",\"placeholder\":");
    json::write_str(&mut out, &prepared.placeholder);
    out.push('}');
    out
}

/// The edits of a renaming, by the URI of the file they change.
pub(in crate::serve) type Changes = BTreeMap<String, Vec<(Range, String)>>;

/// The edits of a renaming in the files of the packages it went
/// through, by the URI of each: the file as it was read, and the
/// edits by their offsets in the text the checker read.
#[derive(Default)]
pub(super) struct Pending(BTreeMap<String, Edits>);

/// A file as it was read, with edits by their offsets in the text the
/// checker read.
type Edits = (Arc<File>, Vec<Edit>);

impl Pending {
    /// Adds `edits` of the files `files`.
    pub(super) fn add(
        &mut self,
        files: &Files,
        edits: Vec<Edit>,
    ) -> Result<(), ResponseError<'static>> {
        for edit in edits {
            let uri = files.uris.get(edit.unit).ok_or_else(unchecked)?;
            let file = files.parsed.get(edit.unit).ok_or_else(unchecked)?;
            let entry = self.0.entry(uri.clone());
            entry
                .or_insert_with(|| (Arc::clone(file), Vec::new()))
                .1
                .push(edit);
        }
        Ok(())
    }

    /// The edits of each file, sorted and without one that is there
    /// twice, as two variants of a package or a type switch give it:
    /// gopls's `SortEdits` and `Compact`. gopls counts the offsets of
    /// an edit in the text it checked, repaired where it had syntax
    /// errors, and names them in the text as given.
    pub(super) fn settled<W>(self, server: &Server<W>) -> Result<Changes, ResponseError<'static>> {
        let mut changes = Changes::new();
        for (uri, (file, mut edits)) in self.0 {
            edits.sort_by_key(|edit| (edit.start, edit.end));
            edits.dedup();
            let lines = server.session.overlay(&uri).map(Overlay::lines);
            let mapper = location::mapper(file.given(), lines);
            let mut ranges = Vec::with_capacity(edits.len());
            for edit in edits {
                let range = mapper.offset_range(edit.start.offset(), edit.end.offset());
                let range = range.map_err(|error| ResponseError::new(0, error.to_string()))?;
                ranges.push((range, edit.new));
            }
            changes.insert(uri, ranges);
        }
        Ok(changes)
    }
}

/// The lines of `conflicts`, each after the place it is about as the
/// directory and the name of its file, the line and the column:
/// gopls's `renamer.errorf`.
pub(super) fn conflicted<W>(server: &Server<W>, place: usize, conflicts: &[Conflict]) -> String {
    let view = server.views.get(place);
    let lines = conflicts.iter().map(|conflict| {
        let placed = view.and_then(|view| view.typed.place(conflict.pos));
        let Some(placed) = placed else {
            return conflict.text.clone();
        };
        let path = protocol::path_of(placed.uri.as_str()).unwrap_or_default();
        let segments: Vec<&str> = path.split('/').collect();
        let short = segments
            .get(segments.len().saturating_sub(2)..)
            .unwrap_or_default()
            .join("/");
        let (line, column) = lookup::with_text(server, placed.uri.as_str(), |text, _| {
            let before = text.get(..placed.offset).unwrap_or_default();
            let line_start = before
                .iter()
                .rposition(|&byte| byte == b'\n')
                .map_or(0, |at| at + 1);
            let line = before.split(|&byte| byte == b'\n').count();
            (line, placed.offset - line_start + 1)
        })
        .unwrap_or((0, 0));
        let gap = if conflict.text.starts_with('\t') {
            ""
        } else {
            " "
        };
        format!("{short}:{line}:{column}:{gap}{}", conflict.text)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// `changes` as the JSON of gopls's `WorkspaceEdit`: a change of
/// each file with the version the editor has of it, or 0 for a file
/// it has not opened. gopls lists the files in the order of a Go
/// map; this lists them by their URIs. The `operations` come after
/// them, in their order.
pub(in crate::serve) fn written_changes<W>(
    server: &Server<W>,
    changes: &Changes,
    operations: &[Operation],
) -> String {
    if changes.is_empty() && operations.is_empty() {
        return "{}".to_owned();
    }
    let mut out = String::from("{\"documentChanges\":[");
    for (at, (uri, edits)) in changes.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        let version = server.session.overlay(uri).map_or(0, Overlay::version);
        out.push_str("{\"textDocument\":{\"version\":");
        out.push_str(&version.to_string());
        out.push_str(",\"uri\":");
        json::write_str(&mut out, uri);
        out.push_str("},\"edits\":[");
        for (index, (range, new)) in edits.iter().enumerate() {
            out.push_str(if index == 0 {
                "{\"range\":"
            } else {
                ",{\"range\":"
            });
            write_range(&mut out, *range);
            out.push_str(",\"newText\":");
            json::write_str(&mut out, new);
            out.push('}');
        }
        out.push_str("]}");
    }
    for (at, operation) in operations.iter().enumerate() {
        if at > 0 || !changes.is_empty() {
            out.push(',');
        }
        written_operation(&mut out, operation);
    }
    out.push_str("]}");
    out
}

/// A change to a file or a directory of a `WorkspaceEdit`, after its
/// edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::serve) enum Operation {
    /// The file or directory at the first URI moves to the second.
    Rename(String, String),
    /// The directory at the URI goes.
    Delete(String),
}

/// Writes `operation` to `out` as the JSON of gopls's `RenameFile` or
/// `DeleteFile`.
fn written_operation(out: &mut String, operation: &Operation) {
    match operation {
        Operation::Rename(old, new) => {
            out.push_str("{\"kind\":\"rename\",\"oldUri\":");
            json::write_str(out, old);
            out.push_str(",\"newUri\":");
            json::write_str(out, new);
        }
        Operation::Delete(uri) => {
            out.push_str("{\"kind\":\"delete\",\"uri\":");
            json::write_str(out, uri);
        }
    }
    out.push('}');
}
