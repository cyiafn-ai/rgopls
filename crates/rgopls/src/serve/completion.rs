//! `textDocument/completion`: gopls's `internal/server/completion.go`.

use std::io::Write;
use std::sync::Arc;

use gosyntax::ast::Pos;
use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::{Position, Range};

use super::around::Around;
use super::checking::{self, UNCHECKED};
use super::client::Level;
use super::diagnostics::write_range;
use super::location::failed;
use super::lookup::{self, At};
use super::options::{Ability, Options as Editor};
use super::server::Server;
use crate::golang::File;
use crate::golang::completion::{
    self, Completion, Item, LabelDetails, Matching, Options, Sources, Surrounding, Switches,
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

/// What rgopls answers for a file whose text gopls changes ten times
/// and then logs.
const STUCK: &str = "rgopls: completion in a file that gopls changes ten times is not built yet";

/// gopls's answer without items.
const EMPTY: &str = "{\"isIncomplete\":true,\"items\":[]}";

/// How many items below other candidates gopls lists at most.
const MAX_DEEP: usize = 3;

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
    let builtin = view.packages.builtin.as_deref();
    let sources = Sources {
        builtin: builtin.and_then(|builtin| server.session.go_file(builtin).ok()),
        deps: held
            .package()
            .deps_by_pkg_path
            .iter()
            .map(|(path, _)| path.as_str().to_owned())
            .collect(),
    };
    let info = held.info().ok_or_else(unchecked)?;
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

/// What the editor takes, as the items are written for it.
struct Form<'a> {
    /// The settings: whether items below other candidates are listed
    /// and whether the text to insert is a snippet.
    switches: Switches,
    /// What the editor takes: edits that insert or replace, the parts
    /// of labels, tags or a mark for deprecated items.
    editor: &'a Editor,
    /// Documentation is Markdown.
    markdown: bool,
    /// Where doc links point.
    link_target: &'a str,
}

/// The JSON of the items: gopls's `toProtocolCompletionItems` and the
/// list around them. Nothing where a range has no place in the file.
fn written(
    items: &[Item],
    surrounding: &Surrounding,
    file: &File,
    form: &Form<'_>,
    incomplete: bool,
) -> Option<String> {
    let replace = file.range(surrounding.start, surrounding.end)?;
    let insert = file.range(surrounding.start, surrounding.cursor)?;
    let suffix = surrounding.suffix();
    let mut out = String::with_capacity(256 * items.len() + 40);
    out.push_str("{\"isIncomplete\":");
    out.push_str(if incomplete { "true" } else { "false" });
    out.push_str(",\"items\":[");
    let mut deep = 0;
    let mut first = true;
    for (i, item) in items.iter().enumerate() {
        if item.depth > 0 {
            if !form.switches.has(Switches::DEEP) || deep >= MAX_DEEP {
                continue;
            }
            deep += 1;
        }
        let text = if form.switches.has(Switches::SNIPPETS) {
            item.snippet()
        } else {
            &item.insert_text
        };
        if text.is_empty() {
            continue;
        }
        if !first {
            out.push(',');
        }
        first = false;
        let ranges = (
            if suffix.is_empty() || text.contains(suffix) {
                replace
            } else {
                insert
            },
            replace,
        );
        write_item(&mut out, file, item, (i, text, ranges), form)?;
    }
    out.push_str("]}");
    Some(out)
}

/// Where an item is in the list and what it puts where: its index, the
/// text, and the ranges to insert and to replace.
type Placed<'t> = (usize, &'t str, (Range, Range));

/// Appends the JSON of `item`, the `i`th, which inserts `text` in the
/// ranges `ranges`, to insert and to replace.
fn write_item(
    out: &mut String,
    file: &File,
    item: &Item,
    (i, text, ranges): Placed<'_>,
    form: &Form<'_>,
) -> Option<()> {
    out.push_str("{\"label\":");
    json::write_str(out, &item.label);
    if form.editor.can(Ability::LabelDetails)
        && let Some(details) = &item.label_details
    {
        write_label_details(out, details);
    }
    out.push_str(",\"kind\":");
    out.push_str(&item.kind.number().to_string());
    let tags = form.editor.can(Ability::CompletionTags);
    if item.deprecated && tags {
        out.push_str(",\"tags\":[1]");
    }
    if !item.detail.is_empty() {
        out.push_str(",\"detail\":");
        json::write_str(out, &item.detail);
    }
    if !item.documentation.is_empty() {
        write_documentation(out, &item.documentation, form);
    }
    if item.deprecated && !tags && form.editor.can(Ability::CompletionDeprecated) {
        out.push_str(",\"deprecated\":true");
    }
    if i == 0 {
        out.push_str(",\"preselect\":true");
    }
    out.push_str(",\"sortText\":\"");
    let index = i.to_string();
    for _ in index.len()..5 {
        out.push('0');
    }
    out.push_str(&index);
    out.push('"');
    let filter = item.insert_text.trim_start_matches(['&', '*']);
    if !filter.is_empty() {
        out.push_str(",\"filterText\":");
        json::write_str(out, filter);
    }
    out.push_str(",\"insertTextFormat\":");
    out.push_str(if form.switches.has(Switches::SNIPPETS) {
        "2"
    } else {
        "1"
    });
    write_text_edit(out, text, ranges, form);
    write_edits(out, file, &item.edits)?;
    out.push('}');
    Some(())
}

/// Appends the parts of a label beside it.
fn write_label_details(out: &mut String, details: &LabelDetails) {
    out.push_str(",\"labelDetails\":{");
    let parts = [
        ("detail", &details.detail),
        ("description", &details.description),
    ];
    let mut first = true;
    for (name, value) in parts {
        if value.is_empty() {
            continue;
        }
        if !first {
            out.push(',');
        }
        first = false;
        json::write_str(out, name);
        out.push(':');
        json::write_str(out, value);
    }
    out.push('}');
}

/// Appends the documentation of an item, as Markdown with its doc links
/// to the site of `linkTarget` or as plain text.
fn write_documentation(out: &mut String, documentation: &str, form: &Form<'_>) {
    out.push_str(",\"documentation\":");
    if form.markdown {
        let target = form.link_target.as_bytes();
        let written = doccomment::parse(documentation.as_bytes()).markdown(target);
        out.push_str("{\"kind\":\"markdown\",\"value\":");
        json::write_str(out, &String::from_utf8_lossy(&written));
        out.push('}');
    } else {
        json::write_str(out, documentation);
    }
}

/// Appends the edit that puts `text` in place: one range, or the ranges
/// to insert and to replace for an editor that takes both.
fn write_text_edit(
    out: &mut String,
    text: &str,
    (insert, replace): (Range, Range),
    form: &Form<'_>,
) {
    out.push_str(",\"textEdit\":");
    if form.editor.can(Ability::InsertReplace) {
        out.push_str("{\"newText\":");
        json::write_str(out, text);
        out.push_str(",\"insert\":");
        write_range(out, insert);
        out.push_str(",\"replace\":");
        write_range(out, replace);
        out.push('}');
    } else {
        write_edit(out, replace, text);
    }
}

/// Appends one edit as gopls's `TextEdit` writes it: range first.
fn write_edit(out: &mut String, range: Range, text: &str) {
    out.push_str("{\"range\":");
    write_range(out, range);
    out.push_str(",\"newText\":");
    json::write_str(out, text);
    out.push('}');
}

/// Appends the edits an item makes beside the place, where it makes
/// any. Nothing where a place is not in the file.
fn write_edits(out: &mut String, file: &File, edits: &[(Pos, String)]) -> Option<()> {
    if edits.is_empty() {
        return Some(());
    }
    out.push_str(",\"additionalTextEdits\":[");
    for (at, (pos, new)) in edits.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        write_edit(out, file.range(*pos, *pos)?, new);
    }
    out.push(']');
    Some(())
}
