//! `textDocument/completion`: gopls's `internal/server/completion.go`.

use std::io::Write;
use std::sync::Arc;

use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::Position;

use super::around::Around;
use super::checking::{self, Held, UNCHECKED};
use super::client::Level;
use super::items::{Form, written};
use super::location::failed;
use super::lookup::{self, At};
use super::options::Ability;
use super::server::Server;
use super::unimported::{members_named, read_env, unimported};
use super::view::View;
use crate::golang::File;
use crate::golang::completion::{
    self, Completion, Item, Matching, Options, Sources, Surrounding, Switches, Unimported, Want,
    documentation,
};
use crate::golang::hover::Sources as _;
use crate::kind::Kind;
use crate::settings::{Choice, Flag, Settings, Text};

/// What rgopls answers for the files whose completions gopls makes
/// with readers of its own.
const UNBUILT: [(Kind, &str); 2] = [
    (
        Kind::Work,
        "rgopls: completion in go.work files is not built yet",
    ),
    (
        Kind::Tmpl,
        "rgopls: completion in template files is not built yet",
    ),
];

/// gopls's error for a range that is not a position.
const NOT_A_POSITION: &str = "textDocument/completion request only applicable for position";

/// What rgopls answers where gopls offers names for the package
/// clause of a file without a package.
const PACKAGE_CLAUSE: &str = "rgopls: completion of package clauses is not built yet";

/// What a completion that offers packages the file does not import
/// gets where the `go` command does not tell goimports the Go
/// environment: gopls fails the request with the command's error.
const UNREAD: &str =
    "rgopls: completion where goimports cannot read the Go environment is not built yet";

/// What rgopls answers for a file whose text gopls changes ten times
/// and then logs.
const STUCK: &str = "rgopls: completion in a file that gopls changes ten times is not built yet";

/// gopls's answer without items.
const EMPTY: &str = "{\"isIncomplete\":true,\"items\":[]}";

/// The settings and abilities of the editor that a completion reads.
fn options<W>(server: &Server<W>, settings: &Settings) -> Options {
    let matching = match settings.choice(Choice::MATCHER) {
        "CaseSensitive" => Matching::CaseSensitive,
        "CaseInsensitive" => Matching::CaseInsensitive,
        _ => Matching::Fuzzy,
    };
    let hover = settings.choice(Choice::HOVER_KIND);
    let can = |ability| server.options.can(ability);
    let switches = [
        (settings.flag(Flag::DEEP_COMPLETION), Switches::DEEP),
        (
            settings.flag(Flag::COMPLETE_UNIMPORTED),
            Switches::UNIMPORTED,
        ),
        (
            settings.flag(Flag::COMPLETION_DOCUMENTATION) && hover != "NoDocumentation",
            Switches::DOCUMENTATION,
        ),
        (hover == "FullDocumentation", Switches::FULL_DOCUMENTATION),
        (
            settings.flag(Flag::USE_PLACEHOLDERS),
            Switches::PLACEHOLDERS,
        ),
        (can(Ability::Snippets), Switches::SNIPPETS),
        (
            settings.flag(Flag::EXPERIMENTAL_POSTFIX_COMPLETIONS),
            Switches::POSTFIX,
        ),
        (
            settings.flag(Flag::COMPLETE_FUNCTION_CALLS),
            Switches::FUNCTION_CALLS,
        ),
    ];
    let switches = switches
        .into_iter()
        .filter(|(on, _)| *on)
        .fold(Switches::default(), |all, (_, switch)| all.and(switch));
    Options { matching, switches }
}

/// The items for the Go file that `asked` names and the name around
/// the place, with their documentation, or nothing.
fn in_go<W: Write + Send>(
    server: &mut Server<W>,
    asked: lookup::Asked<'_>,
) -> Result<Option<Found>, ResponseError<'static>> {
    let uri = asked.uri;
    let held = match checking::package_of(server, asked.view, uri)? {
        Ok(held) => held,
        Err(error) => return without_package(server, &asked, &error),
    };
    let unchecked = || ResponseError::new(0, UNCHECKED.to_owned());
    let Ok(file) = server.session.go_file(uri) else {
        return Ok(None);
    };
    if file.stuck() {
        return failed(STUCK);
    }
    let view = server.views.get(asked.view).ok_or_else(unchecked)?;
    let opts = options(server, &view.folder.settings);
    let mut sources = sources_of(server, view, &held, uri, opts.switches);
    let info = held.info().ok_or_else(unchecked)?;
    let made = loop {
        let view = server.views.get_mut(asked.view).ok_or_else(unchecked)?;
        let made = completion::complete(
            view.typed.store_mut(),
            completion::Asked {
                file: &file,
                info,
                pkg: held.pkg(),
                position: asked.selection.start,
                options: opts,
                sources: &sources,
                test_file: uri.ends_with("_test.go"),
            },
        );
        let Completion::Wants(want) = made else {
            break made;
        };
        fill(server, (asked.view, &held, uri), want, &mut sources)?;
    };
    let (mut items, surrounding) = match made {
        Completion::Nothing => return Ok(None),
        Completion::Failed(error) => {
            return Ok(none_found(
                server,
                &error.to_string(),
                asked.selection.start,
            ));
        }
        Completion::Unbuilt(refusal) => return failed(refusal),
        Completion::Wants(_) => return failed(UNREAD),
        Completion::Listed(items, surrounding) => (items, surrounding),
    };
    let server = &*server;
    let view = server.views.get(asked.view).ok_or_else(unchecked)?;
    let at = At {
        server,
        view,
        info,
        held: &held,
    };
    document(&Around(at, uri), &mut items, opts.switches);
    Ok(Some((items, surrounding, file)))
}

/// Gives `sources` what a completion wants of the view numbered `id`
/// for the file at `uri` of the package `held`.
fn fill<W: Write + Send>(
    server: &mut Server<W>,
    (id, held, uri): (usize, &Held, &str),
    want: Want,
    sources: &mut Sources,
) -> Result<(), ResponseError<'static>> {
    match want {
        Want::Unimported => sources.unimported = Some(imports_read(server, id, uri)?),
        Want::Members(name) => {
            let unchecked = || ResponseError::new(0, UNCHECKED.to_owned());
            let view = server.views.get(id).ok_or_else(unchecked)?;
            let members = members_named(server, view, (held.package(), uri), &name);
            sources.members = Some(members);
        }
    }
    Ok(())
}

/// What a completion in the file at `uri` of `view`, whose package
/// `held` is, needs of the server about other files.
fn sources_of<W: Write + Send>(
    server: &Server<W>,
    view: &View,
    held: &Held,
    uri: &str,
    switches: Switches,
) -> Sources {
    let builtin = view.packages.builtin.as_deref();
    Sources {
        builtin: builtin.and_then(|builtin| server.session.go_file(builtin).ok()),
        deps: held
            .package()
            .deps_by_pkg_path
            .iter()
            .map(|(path, _)| path.as_str().to_owned())
            .collect(),
        unimported: view
            .imports_env
            .as_ref()
            .filter(|_| switches.has(Switches::UNIMPORTED))
            .map(|env| unimported(view, env, uri)),
        members: None,
    }
}

/// Reads goimports' Go environment for the view numbered `id` and
/// keeps it there, and says what a completion in the file at `uri`
/// offers packages the file does not import from. gopls reads that
/// environment the first time it is needed, and again after a
/// failure.
fn imports_read<W: Write + Send>(
    server: &mut Server<W>,
    id: usize,
    uri: &str,
) -> Result<Unimported, ResponseError<'static>> {
    let unchecked = || ResponseError::new(0, UNCHECKED.to_owned());
    let view = server.views.get(id).ok_or_else(unchecked)?;
    let Ok(env) = read_env(&server.host, view, &|| false) else {
        return failed(UNREAD);
    };
    let offered = unimported(view, &env, uri);
    let view = server.views.get_mut(id).ok_or_else(unchecked)?;
    view.imports_env = Some(env);
    Ok(offered)
}

/// What gopls answers for a file without a package, which the
/// checker found `error` for: the package clauses it offers for a
/// file it can read, and else no items, after a log of both errors.
fn without_package<W: Write + Send>(
    server: &Server<W>,
    asked: &lookup::Asked<'_>,
    error: &str,
) -> Result<Option<Found>, ResponseError<'static>> {
    let uri = asked.uri;
    let Err(unread) = server.session.go_file(uri) else {
        return failed(PACKAGE_CLAUSE);
    };
    let error =
        format!("getting file {uri} for Completion: {error} (package completions: {unread})");
    Ok(none_found(server, &error, asked.selection.start))
}

/// No items, after gopls's log of `error` at `position`.
fn none_found<W: Write + Send>(
    server: &Server<W>,
    error: &str,
    position: Position,
) -> Option<Found> {
    let text = format!(
        "no completions found: {error}\n\tposition={}:{}",
        position.line, position.character
    );
    server.link.log(Level::Error, &text);
    None
}

/// The items of a completion, the name around the place, and the file.
type Found = (Vec<Item>, Surrounding, Arc<File>);

/// Gives each item the documentation and deprecation of the object it
/// shows, as the file that declares the object says.
fn document<W: Write + Send>(around: &Around<'_, W>, items: &mut [Item], switches: Switches) {
    let full = switches.has(Switches::FULL_DOCUMENTATION);
    for item in items {
        let Some(declaring) = item.documented.and_then(|obj| around.declaring(obj)) else {
            continue;
        };
        let (text, deprecated) = documentation(&declaring.file, declaring.pos, full);
        item.documentation = text;
        item.deprecated = deprecated;
    }
}

/// The items gopls offers at the place `params` name in their file,
/// as JSON: gopls's `CompletionList`.
///
/// # Errors
///
/// gopls's for a session without a view for the file and a range that
/// is not a position; and where completion is not built: in `go.work`
/// and template files, and for what the completer refuses by name.
pub fn listed<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let asked = lookup::place(server, params)?;
    if asked.selection.start != asked.selection.end {
        return failed(NOT_A_POSITION);
    }
    if let Some((_, refusal)) = UNBUILT.iter().find(|(kind, _)| asked.kind == Some(*kind)) {
        return failed(*refusal);
    }
    if asked.kind != Some(Kind::Go) {
        return Ok(EMPTY.to_owned());
    }
    let Some((items, surrounding, file)) = in_go(server, asked)? else {
        return Ok(EMPTY.to_owned());
    };
    if items.is_empty() {
        return Ok(EMPTY.to_owned());
    }
    let settings = server
        .views
        .get(asked.view)
        .map(|view| Arc::clone(&view.folder));
    let Some(folder) = settings else {
        return Ok(EMPTY.to_owned());
    };
    let opts = options(server, &folder.settings);
    let form = Form {
        switches: opts.switches,
        editor: &server.options,
        markdown: server.options.markup() == "markdown",
        link_target: folder.settings.text(Text::LINK_TARGET),
    };
    let incomplete = form.switches.has(Switches::DEEP) || opts.matching == Matching::Fuzzy;
    let Some(out) = written(&items, &surrounding, &file, &form, incomplete) else {
        return Ok(EMPTY.to_owned());
    };
    Ok(out)
}
