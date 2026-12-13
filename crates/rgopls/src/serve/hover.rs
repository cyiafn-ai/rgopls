//! `textDocument/hover`: gopls's `internal/server/hover.go`.

use std::io::Write;

use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::Range;

use super::checking;
use super::diagnostics::write_range;
use super::location::failed;
use super::lookup::{self, Asked, Read, UNPLACED};
use super::server::Server;
use crate::golang::File;
use crate::golang::definition::Unbuilt as Beside;
use crate::golang::hover::{self, Detail, Hover, Told, Unbuilt};
use crate::kind::Kind;
use crate::settings::Choice;

/// What rgopls answers for the files that gopls reads with readers
/// of its own: assembly, templates, and `go.mod` and `go.work` files,
/// where it explains a requirement and shows the module of a `use`.
const UNBUILT: [(Kind, &str); 4] = [
    (
        Kind::Asm,
        "rgopls: hovers in assembly files are not built yet",
    ),
    (
        Kind::Tmpl,
        "rgopls: hovers in template files are not built yet",
    ),
    (
        Kind::Mod,
        "rgopls: hovers in go.mod files are not built yet",
    ),
    (
        Kind::Work,
        "rgopls: hovers in go.work files are not built yet",
    ),
];

/// What rgopls answers in the file that stands for Go's built-ins,
/// where gopls shows the documentation of a built-in.
const BUILTIN: &str = "rgopls: hovers in the file of the built-ins are not built yet";

/// What rgopls answers for a file whose text gopls changes ten times
/// and then logs.
const STUCK: &str = "rgopls: hovers in a file that gopls changes ten times are not built yet";

/// What rgopls answers for the thing `unbuilt`, which gopls shows
/// with what is not built: documentation, the text of a declaration,
/// the types of a type switch, the value of a constant.
const fn refusal(unbuilt: Unbuilt) -> &'static str {
    match unbuilt {
        Unbuilt::Package => "rgopls: hovers of package names are not built yet",
        Unbuilt::Beside(Beside::Linkname) => {
            "rgopls: hovers of linkname directives are not built yet"
        }
        Unbuilt::Beside(Beside::Embed) => "rgopls: hovers of embed directives are not built yet",
        Unbuilt::Beside(Beside::DocLink) => {
            "rgopls: hovers of doc links in comments are not built yet"
        }
        Unbuilt::Import => "rgopls: hovers of imports are not built yet",
        Unbuilt::TypeCase => "rgopls: hovers of the cases of a type switch are not built yet",
        Unbuilt::Expression => "rgopls: hovers of expressions are not built yet",
        Unbuilt::Constant => "rgopls: hovers of constants are not built yet",
        Unbuilt::Object => "rgopls: hovers of names are not built yet",
        Unbuilt::Beside(Beside::Unplaced) | Unbuilt::Unplaced => UNPLACED,
        Unbuilt::Deep => "rgopls: hovers of types that nest too deep to print are not built yet",
    }
}

/// What gopls tells of the part `range` of a file, as the JSON of its
/// `protocol.Hover`: `text` in the format the editor named as `kind`.
fn written(kind: &str, text: &str, range: Range) -> String {
    let mut out = String::with_capacity(text.len() + 120);
    out.push_str("{\"contents\":{\"kind\":");
    json::write_str(&mut out, kind);
    out.push_str(",\"value\":");
    json::write_str(&mut out, text);
    out.push_str("},\"range\":");
    write_range(&mut out, range);
    out.push('}');
    out
}

/// A part of a file and what gopls tells of it, or nothing.
type Shown = Option<(Range, Told)>;

/// What the selection in a Go file that `asked` names gets, after
/// the package of the file is checked: the part of the file and what
/// gopls tells of it, or nothing.
fn in_go<W: Write + Send>(
    server: &mut Server<W>,
    asked: Asked<'_>,
) -> Result<Shown, ResponseError<'static>> {
    let Asked { selection, uri, .. } = asked;
    let builtin = |server: &Server<W>| {
        let view = server.views.get(asked.view)?;
        view.packages
            .builtin
            .as_deref()
            .map(|builtin| builtin == uri)
    };
    if builtin(server) == Some(true) {
        return failed(BUILTIN);
    }
    let held = match checking::package_of(server, asked.view, uri)? {
        Ok(held) => held,
        Err(error) => return failed(error),
    };
    let Some(info) = held.info() else {
        return failed(checking::UNCHECKED);
    };
    let found = |file: &File| {
        let found = hover::of(file, info, selection);
        (!file.stuck()).then_some(found)
    };
    match lookup::parse_go(server, uri, found) {
        Read::Go(Some(Ok(Hover::Told(range, told)))) => Ok(Some((range, told))),
        Read::Go(Some(Ok(Hover::Nothing))) | Read::Other(_) => Ok(None),
        Read::Go(Some(Ok(Hover::Failed(error)))) => failed(error),
        Read::Go(Some(Ok(Hover::Unbuilt(unbuilt)))) => failed(refusal(unbuilt)),
        Read::Go(Some(Err(error))) => failed(error.to_string()),
        Read::Go(None) => failed(STUCK),
        Read::Unread(error) => failed(error),
    }
}

/// What an editor shows for the selection `params` name in their
/// file, as JSON: so far the types of the results of the function
/// around a `return`, in the format the editor asked for at the
/// start and with the detail that the setting `hoverKind` of the
/// folder names. Without anything to show the answer is `null`, also
/// for a file of a kind without hovers.
///
/// # Errors
///
/// gopls's for a session without a view for the file, a file without
/// a package and a position outside the file, and where hovers are
/// not built: in assembly, template, `go.mod` and `go.work` files,
/// for anything gopls shows but the results of a `return`, and in a
/// package whose types are not checked here.
pub fn shown<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let Some(asked) = lookup::place_go(server, params, &UNBUILT)? else {
        return Ok(String::new());
    };
    let Some((range, told)) = in_go(server, asked)? else {
        return Ok(String::new());
    };
    let kind = server.options.markup();
    let folder = server.views.get(asked.view).map(|view| &view.folder);
    let word = folder.map_or("", |folder| folder.settings.choice(Choice::HOVER_KIND));
    let text = told.text(Detail::named(word), kind == "markdown");
    Ok(written(kind, &text, range))
}
