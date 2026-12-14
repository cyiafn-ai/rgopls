//! `textDocument/hover`: gopls's `internal/server/hover.go`.

use std::io::Write;

use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::{MapError, Range};

use super::around::Around;
use super::diagnostics::write_range;
use super::location::failed;
use super::lookup::{self, Asked, Read, UNPLACED};
use super::server::Server;
use crate::golang::definition::Unbuilt as Beside;
use crate::golang::hover::{self, Detail, Form, Format, Hover, Told, Types, Unbuilt};
use crate::kind::Kind;
use crate::settings::{Choice, Links, Settings, Text};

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

/// What rgopls answers for a file whose text gopls changes ten times
/// and then logs.
const STUCK: &str = "rgopls: hovers in a file that gopls changes ten times are not built yet";

/// What rgopls answers for the thing `unbuilt`, which gopls shows
/// with what is not built: documentation, the text of a declaration,
/// the types of a type switch, the value of a constant.
const fn refusal(unbuilt: Unbuilt) -> &'static str {
    match unbuilt {
        Unbuilt::Beside(Beside::Linkname) => {
            "rgopls: hovers of linkname directives are not built yet"
        }
        Unbuilt::Beside(Beside::Embed) => "rgopls: hovers of embed directives are not built yet",
        Unbuilt::Beside(Beside::DocLink) => {
            "rgopls: hovers of doc links in comments are not built yet"
        }
        Unbuilt::TypeCase => "rgopls: hovers of the cases of a type switch are not built yet",
        Unbuilt::Constant => "rgopls: hovers of constants are not built yet",
        Unbuilt::Builtin => {
            "rgopls: hovers of built-ins without the package builtin are not built yet"
        }
        Unbuilt::DocLinks => {
            "rgopls: hovers of names whose doc comment may hold a doc link are not built yet"
        }
        Unbuilt::Std => {
            "rgopls: hovers of exported names of the standard library are not built yet"
        }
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

/// What rgopls answers where gopls links to the documentation it
/// serves itself.
const DOC_VIEWER: &str = "rgopls: links to the documentation gopls serves are not built yet";

/// What the selection in a Go file that `asked` names gets, after
/// the package of the file is checked: the part of the file and what
/// gopls tells of it, or nothing.
fn in_go<W: Write + Send>(
    server: &mut Server<W>,
    asked: Asked<'_>,
) -> Result<Shown, ResponseError<'static>> {
    let Asked { selection, uri, .. } = asked;
    let view = server.views.get(asked.view);
    if let Some(view) = view.filter(|view| view.packages.builtin.as_deref() == Some(uri)) {
        // gopls looks up a name of the file of the built-ins in the
        // universe, before it looks for a package of the file.
        let file = match server.session.go_file(uri) {
            Ok(file) => file,
            Err(error) => return failed(error),
        };
        return answered(hover::in_builtin_file(&file, view.typed.store(), selection));
    }
    let (found, _) = lookup::in_checked(server, &asked, |file, at| {
        let types = Types {
            store: at.view.typed.store(),
            pkg: at.held.pkg(),
            sources: &Around(at, uri),
        };
        hover::of(file, at.info, types, selection)
    })?;
    match found {
        Read::Go(Some(hover)) => answered(hover),
        Read::Other(_) => Ok(None),
        Read::Go(None) => failed(STUCK),
        Read::Unread(error) => failed(error),
    }
}

/// The answer for the hover `hover`, or for gopls's error where the
/// selection is not in the file.
fn answered(hover: Result<Hover, MapError>) -> Result<Shown, ResponseError<'static>> {
    match hover {
        Ok(Hover::Told(range, told)) => Ok(Some((range, *told))),
        Ok(Hover::Nothing) => Ok(None),
        Ok(Hover::Failed(error)) => failed(error),
        Ok(Hover::Unbuilt(unbuilt)) => failed(refusal(unbuilt)),
        Err(error) => failed(error.to_string()),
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
    let settings = server
        .views
        .get(asked.view)
        .map(|view| &view.folder.settings);
    let links = settings.map_or_else(Links::default, Settings::links);
    let form = Form {
        detail: Detail::named(settings.map_or("", |settings| settings.choice(Choice::HOVER_KIND))),
        format: Format::named(kind),
        link_target: settings.map_or("", |settings| settings.text(Text::LINK_TARGET)),
        linked: links != Links::Off,
    };
    let documented = matches!(form.detail, Detail::Synopsis | Detail::Full);
    if links == Links::Gopls && documented && !told.link_path.is_empty() {
        return failed(DOC_VIEWER);
    }
    Ok(written(kind, &told.text(form), range))
}
