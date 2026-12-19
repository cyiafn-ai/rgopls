//! `textDocument/inlayHint`: gopls's `internal/server/inlay_hint.go`
//! and the start of its `golang.InlayHint`.

use std::collections::{HashMap, HashSet};
use std::io::Write;

use gosyntax::ast::Pos;
use gotypes::settled;
use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::{Mapper, Range};

use super::checking::{self, UNCHECKED};
use super::diagnose;
use super::diagnostics::{write_edit, write_position};
use super::lookup::{self, Read};
use super::server::Server;
use super::sync;
use crate::golang::File;
use crate::golang::inlay::{self, Hint, Shows, Typed, Which};
use crate::kind::Kind;
use crate::settings::Switches;
use crate::views::Source as _;

/// What rgopls answers for a file whose repair gave up.
const STUCK: &str = "rgopls: inlay hints in a file that gopls changes ten times are not built yet";

/// The inlay hints of the file that `params` name, in their range, as
/// JSON. A file of another kind than Go and `go.mod`, a file without
/// any kind of hint turned on and a file without hints answer `null`.
///
/// # Errors
///
/// gopls's for a session without a view for the file, a file without a
/// package, a range outside the file and a `go.mod` file that cannot be
/// read or parsed, and where hints are not built: in a package whose
/// types are not checked here.
pub fn hints<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let uri = lookup::document_uri(params);
    let range = sync::range(params.and_then(|params| params.field("range")));
    let view = lookup::asked(server, uri)?;
    match lookup::kind_of(server, view, uri) {
        Some(Kind::Go) => {}
        Some(Kind::Mod) => return module_hints(server, view, uri),
        Some(Kind::Asm | Kind::Sum | Kind::Work | Kind::Tmpl) | None => return Ok(String::new()),
    }
    let held = checking::package_of(server, view, uri)?
        .map_err(|error| ResponseError::new(0, format!("getting file for InlayHint: {error}")))?;
    let unchecked = || ResponseError::new(0, UNCHECKED.to_owned());
    let enabled = enabled(server, view);
    if enabled.is_empty() {
        return Ok(String::new());
    }
    let Some(span) = read_span(server, uri, range)? else {
        return Ok(String::new());
    };
    let file = server
        .session
        .go_file(uri)
        .map_err(|error| ResponseError::new(0, error))?;
    if file.stuck() {
        return Err(ResponseError::new(0, STUCK.to_owned()));
    }
    let info = held.info().ok_or_else(unchecked)?;
    let store = server
        .views
        .get_mut(view)
        .ok_or_else(unchecked)?
        .typed
        .store_mut();
    // Go expands an instance when a hint first asks for its underlying
    // type; the store here is expanded and the walk run again.
    let found = settled(store, |store| {
        let typed = Typed {
            info,
            store,
            pkg: held.pkg(),
        };
        Some(inlay::hints(&file, typed, &enabled, span))
    });
    Ok(written(&found.ok_or_else(unchecked)?))
}

/// The kinds of hints that the settings of the view at `place` turn
/// on, in the order of [`Which::ALL`].
fn enabled<W: Write + Send>(server: &Server<W>, place: usize) -> Vec<Which> {
    let Some(view) = server.views.get(place) else {
        return Vec::new();
    };
    let mut enabled: Vec<Which> = view
        .folder
        .settings
        .switches(Switches::HINTS)
        .iter()
        .filter(|&(_, &on)| on)
        .filter_map(|(name, _)| Which::of_setting(name))
        .collect();
    enabled.sort_unstable();
    enabled
}

/// The hints of the `go.mod` file `uri` of the view at `place`: where
/// the build selects another version of a module than the file asks
/// for, the version it selects. gopls's `mod.InlayHint`, which takes the
/// packages from a Go map; here they come in the order of the graph.
fn module_hints<W: Write + Send>(server: &mut Server<W>, place: usize, uri: &str) -> Reply {
    let content = server
        .session
        .read(uri)
        .map_err(|error| ResponseError::new(0, error))?
        .into_owned();
    let path = protocol::path_of(uri).unwrap_or_default();
    let file = gomodfile::File::parse(&path, &content)
        .map_err(|errors| ResponseError::new(0, errors.to_string()))?;
    diagnose::await_loaded(server, place);
    let text = |text| String::from_utf8_lossy(file.syntax.text(text)).into_owned();
    let replaces: HashMap<String, &gomodfile::Replace> = file
        .replaces
        .iter()
        .map(|replace| (text(replace.old.path), replace))
        .collect();
    let requires: HashMap<String, &gomodfile::Require> = file
        .requires
        .iter()
        .map(|require| (text(require.module.path), require))
        .collect();
    let mapper = Mapper::new(&content);
    let hint = |line, asked: String, built: &str| module_hint(&file, &mapper, line, &asked, built);
    let mut hints = Vec::new();
    let mut seen = HashSet::new();
    let packages = server
        .views
        .get(place)
        .map(|view| view.packages.graph.packages());
    for package in packages.unwrap_or_default() {
        let Some(module) = &package.module else {
            continue;
        };
        if !seen.insert(module.path.as_str()) {
            continue;
        }
        let built = module
            .replace
            .as_ref()
            .map_or(&module.version, |by| &by.version);
        if let Some(replace) = replaces.get(&module.path)
            && text(replace.new.version) != *built
        {
            hints.extend(hint(replace.syntax, text(replace.new.version), built));
        } else if !replaces.contains_key(&module.path)
            && let Some(require) = requires.get(&module.path)
            && text(require.module.version) != *built
        {
            hints.extend(hint(require.syntax, text(require.module.version), built));
        }
    }
    Ok(written(&hints))
}

/// The hint at the end of the line `line` of the `go.mod` file
/// `file`, which asks for the version `asked` of a module of which the
/// build selects `built`.
fn module_hint(
    file: &gomodfile::File,
    mapper: &Mapper<'_>,
    line: gomodfile::LineId,
    asked: &str,
    built: &str,
) -> Option<Hint> {
    let line: &gomodfile::Line = file.syntax.line(line)?;
    let last = file.syntax.tokens(line.tokens).last()?;
    let end = line.end.byte();
    let start = end.checked_sub(file.syntax.text(*last).len())?;
    let range = mapper.offset_range(start, end).ok()?;
    Some(Hint {
        position: range.start,
        label: built.to_owned(),
        tooltip: Some(format!(
            "The build selects version {built} rather than go.mod's version {asked}."
        )),
        shows: Shows::Parameter,
        edits: vec![(range, built.to_owned())],
        pad_left: false,
        pad_right: true,
    })
}

/// A part of a file, from its first position up to its second.
type Span = (Pos, Pos);

/// The part of the Go file `uri` that hints are found in, as
/// [`span`] reads it from `range`; nothing for a file of another kind.
fn read_span<W: Write + Send>(
    server: &Server<W>,
    uri: &str,
    range: Range,
) -> Result<Option<Span>, ResponseError<'static>> {
    match lookup::parse_go(server, uri, |file| span(file, range)) {
        Read::Go(span) => span.map(Some),
        Read::Other(_) => Ok(None),
        Read::Unread(error) => Err(ResponseError::new(0, error)),
    }
}

/// The part of `file` that hints are found in: the range asked for
/// where its start is before its end in gopls's odd reading, else the
/// whole file.
fn span(file: &File, range: Range) -> Result<Span, ResponseError<'static>> {
    let (start, end) = (range.start, range.end);
    if start.line < end.line || start.character < end.character {
        return file
            .positions(range)
            .map_err(|error| ResponseError::new(0, error.to_string()));
    }
    let len = u32::try_from(file.src().len()).unwrap_or(u32::MAX);
    Ok((Pos::at(0), Pos::at(len)))
}

/// `edits` as a JSON list of gopls's `TextEdit`s.
fn write_edits(out: &mut String, edits: &[(Range, String)]) {
    for (at, (range, text)) in edits.iter().enumerate() {
        out.push(if at == 0 { '[' } else { ',' });
        write_edit(out, *range, text);
    }
    out.push(']');
}

/// `hints` as gopls writes them, `null` for none.
fn written(hints: &[Hint]) -> String {
    let mut out = String::new();
    for hint in hints {
        out.push(if out.is_empty() { '[' } else { ',' });
        out.push_str("{\"position\":");
        write_position(&mut out, hint.position);
        out.push_str(",\"label\":[{\"value\":");
        json::write_str(&mut out, &hint.label);
        if let Some(tooltip) = &hint.tooltip {
            out.push_str(",\"tooltip\":");
            json::write_str(&mut out, tooltip);
        }
        out.push_str("}]");
        match hint.shows {
            Shows::Nothing => {}
            Shows::Type => out.push_str(",\"kind\":1"),
            Shows::Parameter => out.push_str(",\"kind\":2"),
        }
        if !hint.edits.is_empty() {
            out.push_str(",\"textEdits\":");
            write_edits(&mut out, &hint.edits);
        }
        if hint.pad_left {
            out.push_str(",\"paddingLeft\":true");
        }
        if hint.pad_right {
            out.push_str(",\"paddingRight\":true");
        }
        out.push('}');
    }
    if !out.is_empty() {
        out.push(']');
    }
    out
}
