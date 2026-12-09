//! Which files the editor is asked to watch for the server: gopls's
//! `updateWatchedDirectories`, with the patterns its session and each
//! of its views want watched.

use std::collections::BTreeSet;
use std::io::Write;
use std::sync::Arc;

use jsonrpc::{Job, ResponseError};

use super::client::{Level, Refusal};
use super::options::Ability;
use super::server::Server;
use super::view::View;
use super::{fresh, round, status};
use crate::settings::{Choice, List};
use crate::views::{ViewType, in_dir};

/// The method the editor is asked to tell of.
const METHOD: &str = "workspace/didChangeWatchedFiles";

/// A pattern of files to watch: the URI of the directory it starts
/// at, or nothing, and a glob. gopls's `protocol.RelativePattern`.
type Pattern = (String, String);

/// What the editor was asked to watch.
#[derive(Debug, Default)]
pub struct Watched {
    /// The patterns of the last registration that was tried, if one
    /// was. gopls takes them for watched before the editor answers.
    patterns: Option<BTreeSet<Pattern>>,
    /// How many registrations the editor took.
    count: u32,
}

/// The path of the directory of the file `uri`. A view only has URIs
/// of files.
fn dir(uri: &str) -> String {
    protocol::dir_path(uri).unwrap_or_default()
}

/// The directories gopls knows of because `view` read a file in them:
/// those of its `go.mod` files and of the files it was diagnosed
/// with, each with every directory above it. Its `go.work` file is
/// among the latter, or else lies in no directory the view works on.
fn known(view: &View) -> BTreeSet<String> {
    let mut known = BTreeSet::new();
    for uri in view.mod_files().chain(view.read.iter().map(|uri| &**uri)) {
        let mut dir = dir(uri);
        while !dir.is_empty() && !known.contains(&dir) {
            let above = gopath::clean(&gopath::join(&dir, ".."));
            known.insert(dir);
            dir = above;
        }
    }
    known
}

/// Adds to `patterns` what `view` wants watched for an editor named
/// `client`: gopls's `Snapshot.fileWatchingGlobPatterns`.
fn of_view(view: &View, client: &str, patterns: &mut BTreeSet<Pattern>) {
    let settings = &view.folder.settings;
    let gowork = &view.definition.gowork;
    // A `go.work` file outside the folder is watched by itself.
    if !gowork.is_empty() {
        let path = protocol::path_of(gowork).unwrap_or_default();
        if !in_dir(&view.dir(), &path) {
            let name = gowork.rsplit('/').next().unwrap_or_default();
            patterns.insert((protocol::uri_from_path(&dir(gowork)), name.to_owned()));
        }
    }
    for glob in settings.list(List::WORKSPACE_FILES) {
        patterns.insert((String::new(), glob.clone()));
    }
    let mut files = String::from("**/*.{go,mod,sum,work");
    for extension in settings.list(List::TEMPLATE_EXTENSIONS) {
        files.extend([",", extension]);
    }
    files.push('}');
    let mut dirs = Vec::new();
    let kind = view.definition.kind;
    if matches!(kind, ViewType::GoMod | ViewType::GoWork) {
        if kind == ViewType::GoWork {
            let vendor = gopath::join(&dir(gowork), "vendor");
            patterns.insert((protocol::uri_from_path(&vendor), files.clone()));
        }
        for gomod in view.mod_files() {
            let dir = dir(gomod);
            patterns.insert((protocol::uri_from_path(&dir), files.clone()));
            dirs.push(dir);
        }
    } else {
        let root = protocol::path_of(&view.definition.root).unwrap_or_default();
        dirs.push(root.into_owned());
        patterns.insert((String::new(), files));
    }
    // Some editors do not tell of the files of a directory that goes,
    // so each directory gopls knows of is watched by itself for them.
    let subdirs = match settings.choice(Choice::SUBDIR_WATCH_PATTERNS) {
        "on" => true,
        "auto" => matches!(
            client,
            "Visual Studio Code" | "Visual Studio Code - Insiders"
        ),
        _ => false,
    };
    if subdirs {
        let inside = |known: &String| dirs.iter().any(|dir| in_dir(dir, known));
        let known = known(view).into_iter().filter(inside);
        patterns.extend(known.map(|dir| (String::new(), dir)));
    }
}

/// What the session wants watched: the files that may change the set
/// of views, and what each view wants. gopls's
/// `Session.FileWatchingGlobPatterns`.
fn wanted<W>(server: &Server<W>) -> BTreeSet<Pattern> {
    let mut patterns = BTreeSet::from([(String::new(), "**/*.{mod,work}".to_owned())]);
    for view in &server.views {
        of_view(view, &server.client, &mut patterns);
    }
    patterns
}

/// The id of the registration number `count`.
fn id(count: u32) -> String {
    format!("{METHOD}-{count}")
}

/// The parameters that register `patterns` under the number `count`,
/// for an editor that takes a pattern with a directory of its own if
/// `relative`, and one that needs the two joined otherwise.
fn registration(patterns: &BTreeSet<Pattern>, count: u32, relative: bool) -> String {
    let mut text = String::from("{\"registrations\":[{\"id\":");
    json::write_str(&mut text, &id(count));
    text.extend([
        ",\"method\":\"",
        METHOD,
        "\",\"registerOptions\":{\"watchers\":[",
    ]);
    for (place, (base, glob)) in patterns.iter().enumerate() {
        if place > 0 {
            text.push(',');
        }
        text.push_str("{\"globPattern\":");
        if base.is_empty() {
            json::write_str(&mut text, glob);
        } else if relative {
            text.push_str("{\"baseUri\":");
            json::write_str(&mut text, base);
            text.push_str(",\"pattern\":");
            json::write_str(&mut text, glob);
            text.push('}');
        } else {
            let path = protocol::path_of(base).unwrap_or_default();
            json::write_str(&mut text, &gopath::join(&path, glob));
        }
        text.push_str(",\"kind\":7}");
    }
    text.push_str("]}}]}");
    text
}

/// Says that gopls would watch the files of its views itself, beside
/// the editor, as the setting `fileWatcher` asks: its
/// `updateServerSideWatcher`, which is not built.
pub fn by_itself<W: Write>(server: &Server<W>) {
    if !server.views.is_empty() && server.settings.choice(Choice::FILE_WATCHER) != "off" {
        let text = "rgopls: the setting fileWatcher is not built yet";
        server.link.log(Level::Error, text);
    }
}

/// Asks the editor to watch what the session wants watched now, if
/// that is not what it was asked last, on behalf of the request `job`,
/// and then to drop what it watched before: gopls's
/// `updateWatchedDirectories`. An editor that does not let the server
/// register is asked nothing. It returns the editor's refusal, and
/// nothing if the connection ended meanwhile.
pub fn update<W: Write + Send>(
    server: &mut Server<W>,
    job: &Job,
) -> Option<Result<(), ResponseError<'static>>> {
    by_itself(server);
    let patterns = wanted(server);
    let can = server.options.can(Ability::DynamicWatchedFiles);
    if !can || server.watched.patterns.as_ref() == Some(&patterns) {
        return Some(Ok(()));
    }
    let count = server.watched.count;
    let relative = server.options.can(Ability::RelativePatterns);
    let params = registration(&patterns, count, relative);
    // gopls takes the files for watched before the editor answers.
    server.watched.patterns = Some(patterns);
    // gopls diagnoses beside the request, also while the editor has
    // not answered.
    let link = Arc::clone(&server.link);
    let call = |server: &mut Server<W>, params: &str, method| {
        let asked = link.ask_while(job, method, params, || {
            status::look(server);
            round::step_due(server);
            fresh::step(server);
        });
        match asked {
            Ok(_) => Some(Ok(())),
            Err(Refusal::Gone) => None,
            Err(refusal) => Some(Err(refusal.into_error())),
        }
    };
    if let Err(error) = call(server, &params, "client/registerCapability")? {
        return Some(Err(error));
    }
    server.watched.count = count + 1;
    let Some(previous) = count.checked_sub(1) else {
        return Some(Ok(()));
    };
    let mut params = String::from("{\"unregisterations\":[{\"id\":");
    json::write_str(&mut params, &id(previous));
    params.extend([",\"method\":\"", METHOD, "\"}]}"]);
    call(server, &params, "client/unregisterCapability")
}
