//! `textDocument/semanticTokens/full` and `.../range`: gopls's
//! `internal/server/semantic.go` and the start of its
//! `golang.SemanticTokens`.

use std::io::Write;
use std::time::SystemTime;

use gosyntax::ast::Pos;
use gotypes::settled;
use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::Range;

use super::checking::{Held, UNCHECKED};
use super::lookup::{self, Asked, At, Read};
use super::server::Server;
use super::stamp::go_time;
use super::sync;
use crate::golang::semtok::{self, Imports, Mods, Typed};
use crate::golang::{File, objects};
use crate::kind::Kind;
use crate::settings::{Flag, Settings, Switches};

/// The answer without tokens, for a file of another kind and where
/// the setting `semanticTokens` is off.
const EMPTY: &str = r#"{"data":[]}"#;

/// What rgopls answers for a template file, whose tokens gopls finds
/// with its own parser of templates.
const TEMPLATE: &str = "rgopls: semantic tokens in template files are not built yet";

/// What rgopls answers for a file whose repair gave up.
const STUCK: &str =
    "rgopls: semantic tokens in a file that gopls changes ten times are not built yet";

/// The most bytes gopls finds tokens in: its `maxFullFileSize`.
const MOST: usize = 100_000;

/// The tokens of the whole file that `params` name.
///
/// # Errors
///
/// Those of [`tokens`].
pub fn full<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    tokens(server, params, None)
}

/// The tokens of the part of the file that `params` name.
///
/// # Errors
///
/// Those of [`tokens`].
pub fn range<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let range = sync::range(params.and_then(|params| params.field("range")));
    tokens(server, params, Some(range))
}

/// The semantic tokens of the file that `params` name, of `range` in
/// it if there is one, as JSON: gopls's `server.semanticTokens`.
///
/// # Errors
///
/// gopls's for a session without a view for the file, a file without
/// a package, a range outside the file and a part too large, and
/// where tokens are not built: in template files and in a package
/// whose types are not checked here.
fn tokens<W: Write + Send>(
    server: &mut Server<W>,
    params: Option<Value<'_, '_>>,
    range: Option<Range>,
) -> Reply {
    let uri = params.and_then(|params| params.at(&["textDocument", "uri"]));
    let uri = uri.map_or("", Value::text);
    let view = lookup::asked(server, uri)?;
    let settings = server.views.get(view).map(|view| &view.folder.settings);
    if !settings.is_some_and(|settings| settings.flag(Flag::SEMANTIC_TOKENS)) {
        return Ok(EMPTY.to_owned());
    }
    let kind = lookup::kind_of(server, view, uri);
    match kind {
        Some(Kind::Go) => {}
        Some(Kind::Tmpl) => return Err(ResponseError::new(0, TEMPLATE.to_owned())),
        Some(Kind::Asm | Kind::Mod | Kind::Sum | Kind::Work) | None => {
            return Ok(EMPTY.to_owned());
        }
    }
    let asked = Asked {
        selection: Range::default(),
        uri,
        view,
        kind,
    };
    let (read, held) =
        lookup::in_checked(server, &asked, |file, at| prepared(file, at, uri, range))?;
    let asked = match read {
        Read::Go(Some(asked)) => asked?,
        Read::Go(None) => return Err(ResponseError::new(0, STUCK.to_owned())),
        Read::Other(_) => return Ok(EMPTY.to_owned()),
        Read::Unread(error) => return Err(ResponseError::new(0, error)),
    };
    let unchecked = || ResponseError::new(0, UNCHECKED.to_owned());
    let file = server
        .session
        .go_file(uri)
        .map_err(|error| ResponseError::new(0, error))?;
    let info = held.info().ok_or_else(unchecked)?;
    let store = server
        .views
        .get_mut(view)
        .ok_or_else(unchecked)?
        .typed
        .store_mut();
    // Go expands an instance when the walk first asks for its
    // underlying type; the store here is expanded and the walk run
    // again.
    let tokens = settled(store, |store| {
        let shift = objects::shift(info, store)?;
        let typed = Typed {
            info,
            store,
            pkg: held.pkg(),
            shift,
        };
        Some(semtok::tokens(&file, typed, &asked.imports, asked.span))
    });
    let mut tokens = tokens.ok_or_else(unchecked)?;
    Ok(written(&semtok::encode(
        &mut tokens,
        asked.kinds,
        asked.mods,
    )))
}

/// What a request for tokens takes from the file and its view before
/// the walk: the part asked for, the imports of the package, and the
/// kinds and modifiers to write.
struct Prepared {
    /// Where the part asked for starts and ends.
    span: (Pos, Pos),
    /// The imports of the package.
    imports: Imports,
    /// The bits of the kinds to write.
    kinds: u32,
    /// The bits of the modifiers to write.
    mods: u32,
}

/// What the walk over `range` in `file`, or all of it, takes.
fn prepared<W>(
    file: &File,
    at: At<'_, W>,
    uri: &str,
    range: Option<Range>,
) -> Result<Prepared, ResponseError<'static>> {
    let span = match range {
        Some(range) => file
            .positions(range)
            .map_err(|error| ResponseError::new(0, error.to_string()))?,
        None => (
            Pos::at(0),
            Pos::at(u32::try_from(file.src().len()).unwrap_or(u32::MAX)),
        ),
    };
    let size = span.1.offset().saturating_sub(span.0.offset());
    if size > MOST {
        let path = protocol::path_of(uri).unwrap_or_default();
        let text = format!("semantic tokens: range {path} too large ({size} > {MOST})");
        return Err(ResponseError::new(0, text));
    }
    let (kinds, mut mods) = enabled(
        at.server.options.semantic_tokens(),
        &at.view.folder.settings,
    );
    if at.view.packages.builtin.as_deref() == Some(uri) {
        mods &= !Mods::SHADOWING.0;
    }
    Ok(Prepared {
        span,
        imports: imports_of(at, at.held),
        kinds,
        mods,
    })
}

/// The imports of the package of `held` by name, and the name of the
/// package of each import path.
fn imports_of<W>(at: At<'_, W>, held: &Held) -> Imports {
    let mut imports = Imports::default();
    let store = at.view.typed.store();
    let package = held.package();
    let files = package.compiled_go_files.iter().zip(&held.checked().files);
    for (uri, info) in files {
        if let Ok(file) = at.server.session.go_file(uri.as_str()) {
            imports.note(file.tree(), info, store);
        }
    }
    for import in &package.deps_by_imp_path {
        let to = import.to.as_ref();
        let dep = to.and_then(|to| at.view.packages.graph.package(to.as_str()));
        if let Some(dep) = dep {
            let path = import.path.as_str().to_owned();
            imports.names.insert(path, dep.name.clone());
        }
    }
    imports
}

/// The kinds and modifiers of tokens that the editor takes, `asked`,
/// less those the settings turn off: gopls's
/// `EnabledSemanticTokenTypes` and `EnabledSemanticTokenModifiers`.
fn enabled(asked: (u32, u32), settings: &Settings) -> (u32, u32) {
    let off = |switches: Switches, legend: &[&str]| {
        let switches = settings.switches(switches);
        let places = legend.iter().enumerate();
        let off = places.filter(|(_, name)| switches.get(**name) == Some(&false));
        off.fold(0, |bits, (place, _)| bits | 1 << place)
    };
    let mut kinds = asked.0
        & !off(
            Switches::SEMANTIC_TOKEN_TYPES,
            &super::capabilities::TOKEN_TYPES,
        );
    if settings.flag(Flag::NO_SEMANTIC_STRING) {
        kinds &= !(1 << semtok::Kind::String.index());
    }
    if settings.flag(Flag::NO_SEMANTIC_NUMBER) {
        kinds &= !(1 << semtok::Kind::Number.index());
    }
    let mods = asked.1
        & !off(
            Switches::SEMANTIC_TOKEN_MODIFIERS,
            &super::capabilities::TOKEN_MODIFIERS,
        );
    (kinds, mods)
}

/// The encoded tokens `data` as the JSON of gopls's
/// `protocol.SemanticTokens`, with the time as its result id.
fn written(data: &[u32]) -> String {
    let mut out = String::with_capacity(data.len() * 4 + 64);
    out.push_str(r#"{"resultId":"#);
    json::write_str(&mut out, &go_time(SystemTime::now()));
    out.push_str(r#","data":["#);
    for (at, number) in data.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        json::write_int(&mut out, i64::from(*number));
    }
    out.push_str("]}");
    out
}
