//! `textDocument/hover`: gopls's `internal/server/hover.go`.

use std::collections::HashSet;
use std::io::Write;

use gosyntax::ast::Pos;
use gotypes::{ObjId, Sizes};
use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::{MapError, Range};

use super::definition::{Lacking, standing_for};
use super::diagnostics::write_range;
use super::location::failed;
use super::lookup::{self, Asked, At, Read, UNPLACED};
use super::server::Server;
use crate::golang::definition::Unbuilt as Beside;
use crate::golang::hover::{
    self, Belongs, Declaring, Detail, Form, Format, Hover, Sources, Standing, Told, Types, Unbuilt,
};
use crate::kind::Kind;
use crate::load::Module;
use crate::metadata::{Graph, Package};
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
        Unbuilt::Constant => "rgopls: hovers of constants are not built yet",
        Unbuilt::Object => "rgopls: hovers of names of types and packages are not built yet",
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

/// Whether one of the comma-separated `globs` matches the leading
/// elements of the import path `target`: gopls's `globsMatchPath`.
fn globs_match_path(globs: &str, target: &str) -> bool {
    globs
        .split(',')
        .filter(|glob| !glob.is_empty())
        .any(|glob| {
            // A glob of n elements is matched against the first n of the
            // path. A path of fewer cannot match: every slash of a glob
            // matches only a slash.
            let wanted = glob.matches('/').count();
            let prefix = target
                .match_indices('/')
                .nth(wanted)
                .and_then(|(at, _)| target.get(..at))
                .unwrap_or(target);
            golist::match_path(glob.as_bytes(), prefix.as_bytes()).unwrap_or(false)
        })
}

/// The package among `start` and the packages it depends on, first
/// found in the order of their paths, whose compiled files hold
/// `uri`: gopls's `findFileInDeps`.
fn in_deps<'a>(graph: &'a Graph, start: &'a Package, uri: &str) -> Option<&'a Package> {
    let mut seen = HashSet::new();
    let mut todo = vec![start];
    while let Some(package) = todo.pop() {
        if !seen.insert(package.id.as_str()) {
            continue;
        }
        if package
            .compiled_go_files
            .iter()
            .any(|file| file.as_str() == uri)
        {
            return Some(package);
        }
        let deps = package.deps_by_pkg_path.iter().rev();
        todo.extend(deps.filter_map(|(_, id)| graph.package(id.as_str()).map(AsRef::as_ref)));
    }
    None
}

/// What a link writes for the module `module`: gopls's
/// `ResolvedString`, the path and version of what stands in for it.
fn resolved(module: &Module) -> String {
    let used = module.replace.as_deref().unwrap_or(module);
    format!("{}@{}", used.path, used.version)
}

/// What the server knows of the packages around a hovered file, and
/// the URI of that file.
struct Around<'a, W>(At<'a, W>, &'a str);

impl<W> std::fmt::Debug for Around<'_, W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl<W: Write + Send> Sources for Around<'_, W> {
    fn declaring(&self, obj: ObjId) -> Option<Declaring> {
        let At {
            server, view, held, ..
        } = self.0;
        let object = view.typed.store().objects.get(obj)?;
        let placed = view.typed.place(object.pos)?;
        let uri = placed.uri.as_str();
        let file = server.session.go_file(uri).ok()?;
        let package = in_deps(&view.packages.graph, held.package(), uri)?;
        let module = match package.module.as_deref() {
            None => Belongs::Nothing,
            Some(module) if module.version.is_empty() => Belongs::Module,
            Some(module) => Belongs::Versioned(module.path.clone(), resolved(module)),
        };
        Some(Declaring {
            file,
            pos: Pos::at(u32::try_from(placed.offset).ok()?),
            here: uri == self.1,
            for_test: !package.for_test.as_str().is_empty(),
            module,
        })
    }

    fn private(&self, path: &str) -> bool {
        globs_match_path(&self.0.view.folder.env.goprivate, path)
    }

    fn sizes(&self) -> Sizes {
        self.0.held.package().sizes
    }

    fn built_in(&self, obj: ObjId) -> Standing {
        let At { server, view, .. } = self.0;
        let object = view.typed.store().objects.get(obj).ok_or(Hover::Nothing)?;
        let uri = match standing_for(view, object) {
            Ok(uri) => uri,
            Err(Lacking::Said(error)) => return Err(Hover::Failed(error.into())),
            Err(Lacking::Builtin) => return Err(Hover::Unbuilt(Unbuilt::Builtin)),
        };
        let file = server.session.go_file(uri);
        file.map_err(|error| Hover::Failed(error.into()))
    }
}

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

#[cfg(test)]
mod tests {
    use super::globs_match_path;

    /// Go's answers for a copy of gopls's `globsMatchPath`: a list of
    /// globs, an import path, and whether one glob matches it.
    /// Globs, a path, and whether gopls finds that they match.
    type Case = (&'static str, &'static str, bool);

    const MATCHED: [Case; 160] = [
        ("", "", false),
        ("", "example.com", false),
        ("", "example.com/defs", false),
        ("", "example.com/defs/lib", false),
        ("", "example.org/defs", false),
        ("", "a", false),
        ("", "a/b", false),
        ("", "/", false),
        ("", "example.com/", false),
        ("", "x/example.com", false),
        (",", "", false),
        (",", "example.com", false),
        (",", "example.com/defs", false),
        (",", "example.com/defs/lib", false),
        (",", "example.org/defs", false),
        (",", "a", false),
        (",", "a/b", false),
        (",", "/", false),
        (",", "example.com/", false),
        (",", "x/example.com", false),
        ("example.com", "", false),
        ("example.com", "example.com", true),
        ("example.com", "example.com/defs", true),
        ("example.com", "example.com/defs/lib", true),
        ("example.com", "example.org/defs", false),
        ("example.com", "a", false),
        ("example.com", "a/b", false),
        ("example.com", "/", false),
        ("example.com", "example.com/", true),
        ("example.com", "x/example.com", false),
        ("example.com/defs", "", false),
        ("example.com/defs", "example.com", false),
        ("example.com/defs", "example.com/defs", true),
        ("example.com/defs", "example.com/defs/lib", true),
        ("example.com/defs", "example.org/defs", false),
        ("example.com/defs", "a", false),
        ("example.com/defs", "a/b", false),
        ("example.com/defs", "/", false),
        ("example.com/defs", "example.com/", false),
        ("example.com/defs", "x/example.com", false),
        ("*.com", "", false),
        ("*.com", "example.com", true),
        ("*.com", "example.com/defs", true),
        ("*.com", "example.com/defs/lib", true),
        ("*.com", "example.org/defs", false),
        ("*.com", "a", false),
        ("*.com", "a/b", false),
        ("*.com", "/", false),
        ("*.com", "example.com/", true),
        ("*.com", "x/example.com", false),
        ("example.com/*", "", false),
        ("example.com/*", "example.com", false),
        ("example.com/*", "example.com/defs", true),
        ("example.com/*", "example.com/defs/lib", true),
        ("example.com/*", "example.org/defs", false),
        ("example.com/*", "a", false),
        ("example.com/*", "a/b", false),
        ("example.com/*", "/", false),
        ("example.com/*", "example.com/", true),
        ("example.com/*", "x/example.com", false),
        ("example.com/defs/lib/x", "", false),
        ("example.com/defs/lib/x", "example.com", false),
        ("example.com/defs/lib/x", "example.com/defs", false),
        ("example.com/defs/lib/x", "example.com/defs/lib", false),
        ("example.com/defs/lib/x", "example.org/defs", false),
        ("example.com/defs/lib/x", "a", false),
        ("example.com/defs/lib/x", "a/b", false),
        ("example.com/defs/lib/x", "/", false),
        ("example.com/defs/lib/x", "example.com/", false),
        ("example.com/defs/lib/x", "x/example.com", false),
        ("a,example.com", "", false),
        ("a,example.com", "example.com", true),
        ("a,example.com", "example.com/defs", true),
        ("a,example.com", "example.com/defs/lib", true),
        ("a,example.com", "example.org/defs", false),
        ("a,example.com", "a", true),
        ("a,example.com", "a/b", true),
        ("a,example.com", "/", false),
        ("a,example.com", "example.com/", true),
        ("a,example.com", "x/example.com", false),
        (",,example.com,", "", false),
        (",,example.com,", "example.com", true),
        (",,example.com,", "example.com/defs", true),
        (",,example.com,", "example.com/defs/lib", true),
        (",,example.com,", "example.org/defs", false),
        (",,example.com,", "a", false),
        (",,example.com,", "a/b", false),
        (",,example.com,", "/", false),
        (",,example.com,", "example.com/", true),
        (",,example.com,", "x/example.com", false),
        ("[", "", false),
        ("[", "example.com", false),
        ("[", "example.com/defs", false),
        ("[", "example.com/defs/lib", false),
        ("[", "example.org/defs", false),
        ("[", "a", false),
        ("[", "a/b", false),
        ("[", "/", false),
        ("[", "example.com/", false),
        ("[", "x/example.com", false),
        ("example.com/[", "", false),
        ("example.com/[", "example.com", false),
        ("example.com/[", "example.com/defs", false),
        ("example.com/[", "example.com/defs/lib", false),
        ("example.com/[", "example.org/defs", false),
        ("example.com/[", "a", false),
        ("example.com/[", "a/b", false),
        ("example.com/[", "/", false),
        ("example.com/[", "example.com/", false),
        ("example.com/[", "x/example.com", false),
        ("*", "", true),
        ("*", "example.com", true),
        ("*", "example.com/defs", true),
        ("*", "example.com/defs/lib", true),
        ("*", "example.org/defs", true),
        ("*", "a", true),
        ("*", "a/b", true),
        ("*", "/", true),
        ("*", "example.com/", true),
        ("*", "x/example.com", true),
        ("*/*", "", false),
        ("*/*", "example.com", false),
        ("*/*", "example.com/defs", true),
        ("*/*", "example.com/defs/lib", true),
        ("*/*", "example.org/defs", true),
        ("*/*", "a", false),
        ("*/*", "a/b", true),
        ("*/*", "/", true),
        ("*/*", "example.com/", true),
        ("*/*", "x/example.com", true),
        ("example.co?", "", false),
        ("example.co?", "example.com", true),
        ("example.co?", "example.com/defs", true),
        ("example.co?", "example.com/defs/lib", true),
        ("example.co?", "example.org/defs", false),
        ("example.co?", "a", false),
        ("example.co?", "a/b", false),
        ("example.co?", "/", false),
        ("example.co?", "example.com/", true),
        ("example.co?", "x/example.com", false),
        ("example.com/", "", false),
        ("example.com/", "example.com", false),
        ("example.com/", "example.com/defs", false),
        ("example.com/", "example.com/defs/lib", false),
        ("example.com/", "example.org/defs", false),
        ("example.com/", "a", false),
        ("example.com/", "a/b", false),
        ("example.com/", "/", false),
        ("example.com/", "example.com/", true),
        ("example.com/", "x/example.com", false),
        ("/", "", false),
        ("/", "example.com", false),
        ("/", "example.com/defs", false),
        ("/", "example.com/defs/lib", false),
        ("/", "example.org/defs", false),
        ("/", "a", false),
        ("/", "a/b", false),
        ("/", "/", true),
        ("/", "example.com/", false),
        ("/", "x/example.com", false),
    ];

    #[test]
    fn private_paths_are_those_gopls_finds() {
        for (globs, target, matched) in MATCHED {
            assert_eq!(
                globs_match_path(globs, target),
                matched,
                "{globs:?} {target:?}"
            );
        }
    }
}
