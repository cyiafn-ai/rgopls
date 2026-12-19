//! `workspace/symbol`: gopls's `internal/server/workspace_symbol.go`
//! and what its `golang.WorkspaceSymbols` reads of each view: the
//! packages to look in, their files and the directory filters.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Arc;

use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::Range;

use super::diagnose;
use super::packages::between;
use super::server::Server;
use super::symbols::information;
use crate::filters::Filters;
use crate::golang::File;
use crate::golang::symbols::Kind;
use crate::golang::wsymbol::{Found, Matcher, Matching, Ranked, Space, Style};
use crate::metadata::{Package, of_arguments};
use crate::settings::{Choice, List};

/// What rgopls answers where gopls cannot read a file of a package.
const UNREAD: &str = "rgopls: workspace symbols with a file that cannot be read are not built yet";

/// A file to match, with its package.
struct Work {
    /// The package that has the file.
    package: Arc<Package>,
    /// Whether the package is one its view works on.
    workspace: bool,
    /// The URI of the file.
    uri: Box<str>,
    /// The file, which keeps its symbols.
    file: Arc<File>,
}

/// The symbols of every view that the query of `params` matches, best
/// first, at most 100, as a list of `SymbolInformation`; `null` for an
/// empty query or no match.
///
/// # Errors
///
/// None yet but refusals.
pub fn symbols<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let query = params
        .and_then(|params| params.at(&["query"]))
        .map_or("", Value::text);
    let mut out = String::new();
    for (at, symbol) in matched(server, query)?.iter().enumerate() {
        out.push(if at == 0 { '[' } else { ',' });
        information(
            &mut out,
            &symbol.uri,
            symbol.range,
            (&symbol.name, symbol.kind),
            symbol.package.pkg_path.as_str(),
        );
    }
    if !out.is_empty() {
        out.push(']');
    }
    Ok(out)
}

/// A symbol that a query matches.
pub struct Matched {
    /// The URI of its file.
    pub uri: Box<str>,
    /// Its range there.
    pub range: Range,
    /// Its name as the answer qualifies it.
    pub name: String,
    /// Its kind.
    pub kind: Kind,
    /// The package that has its file.
    pub package: Arc<Package>,
}

/// The symbols of every view that `query` matches, best first, at most
/// 100: gopls's `golang.WorkspaceSymbols`. An empty query matches none.
///
/// # Errors
///
/// None yet but refusals.
pub fn matched<W: Write + Send>(
    server: &mut Server<W>,
    query: &str,
) -> Result<Vec<Matched>, ResponseError<'static>> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let mut work = Vec::new();
    let mut seen: BTreeMap<Box<str>, *const Package> = BTreeMap::new();
    for place in 0..server.views.len() {
        diagnose::await_loaded(server, place);
        work_of(server, place, &mut seen, &mut work)?;
    }
    let matching = Matching::of_setting(server.settings.choice(Choice::SYMBOL_MATCHER));
    let style = Style::of_setting(server.settings.choice(Choice::SYMBOL_STYLE));
    let mut matcher = Matcher::new(matching, query);
    let mut ranked = Ranked::default();
    for (at, one) in work.iter().enumerate() {
        let space = Space {
            path: one.package.pkg_path.as_str(),
            name: &one.package.name,
            arguments: of_arguments(one.package.id.as_str()),
            workspace: one.workspace,
        };
        ranked.file(
            (style, &mut matcher),
            space,
            at,
            one.file.workspace_symbols(),
        );
    }
    let mut found = ranked.into_found();
    // gopls ranks on goroutines, so symbols of one name and score come
    // in the order they were found in: here in that of their places.
    for run in found.chunk_by_mut(|one, next| one.name == next.name) {
        run.sort_by(|one, other| {
            let uri = |symbol: &Found| work.get(symbol.file).map(|one| &one.uri);
            let start = |symbol: &Found| (symbol.range.start.line, symbol.range.start.character);
            uri(one)
                .cmp(&uri(other))
                .then_with(|| start(one).cmp(&start(other)))
        });
    }
    let symbols = found.into_iter().filter_map(|symbol| {
        let one = work.get(symbol.file)?;
        Some(Matched {
            uri: one.uri.clone(),
            range: symbol.range,
            name: symbol.name,
            kind: symbol.kind,
            package: Arc::clone(&one.package),
        })
    });
    Ok(symbols.collect())
}

/// Adds to `work` the files of the view at `place` that no package
/// before claimed in `seen`, with their symbols: the loop of gopls's
/// `collectSymbols` over one snapshot.
fn work_of<W: Write + Send>(
    server: &Server<W>,
    place: usize,
    seen: &mut BTreeMap<Box<str>, *const Package>,
    work: &mut Vec<Work>,
) -> Result<(), ResponseError<'static>> {
    let Some(view) = server.views.get(place) else {
        return Ok(());
    };
    let settings = &view.folder.settings;
    let filters = Filters::new(settings.list(List::DIRECTORY_FILTERS));
    let folder = protocol::path_of(&view.folder.dir).unwrap_or_default();
    let ours = |package: &Package| {
        let workspace = &view.packages.workspace;
        workspace
            .binary_search_by(|(id, _)| id.cmp(&package.id))
            .is_ok()
    };
    let all = settings.choice(Choice::SYMBOL_SCOPE) == "all";
    let mut packages: Vec<&Arc<Package>> = view
        .packages
        .graph
        .packages()
        .iter()
        .filter(|package| (all || ours(package)) && !between(package))
        .collect();
    packages.sort_by_key(|package| {
        (
            Reverse(ours(package)),
            Reverse(package.compiled_go_files.len()),
        )
    });
    for package in claim(packages, seen) {
        let workspace = ours(package);
        let mut files: Vec<&str> = Vec::new();
        for uri in package.go_files.iter().chain(&package.compiled_go_files) {
            if !files.contains(&uri.as_str()) {
                files.push(uri.as_str());
            }
        }
        let mut parsed = Vec::with_capacity(files.len());
        for uri in files {
            let file = server.session.go_file(uri);
            let file = file.map_err(|_unread| ResponseError::new(0, UNREAD.to_owned()))?;
            parsed.push((uri, file));
        }
        for (uri, file) in parsed {
            let path = protocol::path_of(uri).unwrap_or_default();
            let below = path.strip_prefix(&*folder).unwrap_or(&path);
            if !filters.includes(below) || seen.get(uri) != Some(&Arc::as_ptr(package)) {
                continue;
            }
            work.push(Work {
                package: Arc::clone(package),
                workspace,
                uri: uri.into(),
                file,
            });
        }
    }
    Ok(())
}

/// The packages of `packages`, in order, that are the first in `seen`
/// to list one of their files, each such file marked there as theirs.
fn claim<'p>(
    packages: Vec<&'p Arc<Package>>,
    seen: &mut BTreeMap<Box<str>, *const Package>,
) -> Vec<&'p Arc<Package>> {
    let mut claimed = Vec::new();
    for package in packages {
        let mut used = false;
        for uri in package.go_files.iter().chain(&package.compiled_go_files) {
            if !seen.contains_key(uri.as_str()) {
                seen.insert(uri.as_str().into(), Arc::as_ptr(package));
                used = true;
            }
        }
        if used {
            claimed.push(package);
        }
    }
    claimed
}
