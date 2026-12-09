//! What a view says of its `go.work` and `go.mod` files, before and
//! after its packages are asked for: gopls's `diagnose` up to the
//! point where it has no package to look at, with `work.Diagnostics`,
//! `mod.ParseDiagnostics`, the load of `Snapshot.initialize` for a
//! view that has none behind it, and `extractGoCommandErrors`.

use std::io::{ErrorKind, Write};
use std::path::Path;

use gomodfile::{File, ParseErrors, WorkFile};
use protocol::{Mapper, Range};

use super::client::Level;
use super::diagnostics::{Diagnostic, ERROR, LIST, Report};
use super::loading;
use super::server::Server;
use super::view::{Failure, View};
use crate::settings::Choice;
use crate::views::Source as _;

/// Who finds what is wrong with the words of a module file.
const SYNTAX: &str = "syntax";

/// The path of the file `uri` names. A view only has URIs of files.
fn path(uri: &str) -> String {
    protocol::path_of(uri).unwrap_or_default().into_owned()
}

/// What is wrong with the words of a module file whose text is
/// `content`, as the parser said with `errors`: each at the byte where
/// the parser found it, in the words of Go's `modfile` without the
/// place.
fn faults(content: &[u8], errors: &ParseErrors) -> Vec<Diagnostic> {
    let mapper = Mapper::new(content);
    let fault = |error: &gomodfile::ParseError| {
        let at = error.pos().byte;
        Some(Diagnostic {
            range: mapper.offset_range(at, at).ok()?,
            severity: ERROR,
            source: SYNTAX,
            message: error.message().to_owned(),
        })
    };
    errors.list().iter().filter_map(fault).collect()
}

/// Logs that gopls could not do `what` for `view`, a part of its
/// diagnosis, because of `error`.
fn warn<W: Write>(server: &Server<W>, view: &View, what: &str, error: &str) {
    let text = format!("warning: while {what}: {error}{}", view.labels());
    server.link.log(Level::Error, &text);
}

/// What `view` says of its `go.work` file, if it has one: what the
/// parser refuses, or else every directory the file uses that has no
/// `go.mod`. gopls's `work.Diagnostics`. A file that parses is said to
/// have nothing wrong when no directory is missing. The `go.mod` files
/// it looked for join `read`.
fn of_work<W: Write>(server: &Server<W>, view: &View, diagnosis: &mut Diagnosis) {
    let gowork = &view.definition.gowork;
    if gowork.is_empty() {
        return;
    }
    let content = match server.session.read(gowork) {
        Ok(content) => content,
        Err(error) => return warn(server, view, "diagnosing go.work file", &error),
    };
    let name = path(gowork);
    let found = match WorkFile::parse(&name, &content) {
        Ok(file) => {
            let used = used(&name, &file);
            let found = missing(server, &content, &file, &used);
            diagnosis
                .read
                .extend(used.into_iter().map(String::into_boxed_str));
            found
        }
        Err(errors) => faults(&content, &errors),
    };
    diagnosis
        .report
        .entry(gowork.clone())
        .or_default()
        .extend(found);
}

/// The URI of the `go.mod` file of each directory that the `go.work`
/// file `file` at the path `name` uses, in the order of the file.
fn used(name: &str, file: &WorkFile) -> Vec<String> {
    let dir = Path::new(name)
        .parent()
        .and_then(Path::to_str)
        .unwrap_or("");
    let gomod = |used: &gomodfile::Entry| {
        let written = String::from_utf8_lossy(file.syntax.text(used.value));
        let module = if gopath::is_abs(&written) {
            written.into_owned()
        } else {
            gopath::join(dir, &written)
        };
        protocol::uri_from_path(&gopath::join(&module, "go.mod"))
    };
    file.uses.iter().map(gomod).collect()
}

/// The directories the `go.work` file `file`, whose text is `content`,
/// uses that have no `go.mod` file, each at its line. `used` has the
/// URI of that file for each.
fn missing<W>(
    server: &Server<W>,
    content: &[u8],
    file: &WorkFile,
    used: &[String],
) -> Vec<Diagnostic> {
    let mapper = Mapper::new(content);
    // An open file is there whatever is on disk, and only a file that
    // is not there counts: not one that cannot be read.
    let lacks = |(_, gomod): &(&gomodfile::Entry, &String)| {
        server.session.overlay(gomod).is_none()
            && std::fs::metadata(path(gomod))
                .is_err_and(|error| error.kind() == ErrorKind::NotFound)
    };
    let said = |(used, _): (&gomodfile::Entry, &String)| {
        let line = file.syntax.line(used.syntax)?;
        let written = String::from_utf8_lossy(file.syntax.text(used.value));
        Some(Diagnostic {
            range: mapper
                .offset_range(line.start.byte(), line.end.byte())
                .ok()?,
            severity: ERROR,
            source: "go.work file",
            message: format!("directory {written} does not contain a module"),
        })
    };
    let each = file.uses.iter().zip(used);
    each.filter(lacks).filter_map(said).collect()
}

/// What `view` says of the words of its `go.mod` files: gopls's
/// `mod.ParseDiagnostics`. When one of the files cannot be read, gopls
/// says nothing of any, and logs that for this part of the diagnosis
/// and for the two after it, which look for newer and for vulnerable
/// modules and need the same files.
fn of_mods<W: Write>(server: &Server<W>, view: &View, report: &mut Report) {
    let mut found = Vec::new();
    let mut unread = None;
    for gomod in view.mod_files() {
        match server.session.read(gomod) {
            // gopls reads the files side by side and keeps the error
            // that came first. Here it is that of the first file.
            Err(error) => unread = unread.or(Some(error)),
            Ok(content) => {
                if let Err(errors) = File::parse(&path(gomod), &content) {
                    found.push((gomod, faults(&content, &errors)));
                }
            }
        }
    }
    if let Some(error) = unread {
        for what in ["go.mod file", "go.mod upgrades", "vulnerabilities"] {
            warn(server, view, &format!("diagnosing {what}"), &error);
        }
        return;
    }
    for (gomod, faults) in found {
        report.entry(gomod.to_owned()).or_default().extend(faults);
    }
    let imports = view.folder.settings.choice(Choice::VULNCHECK) == "Imports";
    if imports && view.mod_files().next().is_some() {
        // gopls then looks up the modules that the packages import.
        let text = "rgopls: the setting vulncheck is not built yet";
        server.link.log(Level::Error, text);
    }
}

/// Where the `go.mod` file whose text is `content` names its module,
/// or its very start if it names none or cannot be parsed, in which
/// case nothing is returned.
fn module_line(name: &str, content: &[u8]) -> Option<Range> {
    let file = File::parse(name, content).ok()?;
    let line = file
        .module
        .and_then(|module| file.syntax.line(module.syntax));
    let (start, end) = line.map_or((0, 0), |line| (line.start.byte(), line.end.byte()));
    Mapper::new(content).offset_range(start, end).ok()
}

/// What `view` says of its `go.mod` files after the `go` command
/// failed to list its packages with `error`: the error, at the line
/// that names the module of each. gopls's `extractGoCommandErrors`.
/// It says nothing when one of the files cannot be read or parsed,
/// which is said elsewhere, or when the command says so itself.
fn of_failure<W: Write>(server: &Server<W>, view: &View, error: &str, report: &mut Report) {
    let mut found = Vec::new();
    for gomod in view.mod_files() {
        let read = server.session.read(gomod).ok();
        let range = read.and_then(|content| module_line(&path(gomod), &content));
        let Some(range) = range else {
            return;
        };
        found.push((gomod, range));
    }
    if found.is_empty() || error.contains("errors parsing go.mod") {
        return;
    }
    // gopls looks for a module with its version in the error, puts
    // what it says at the line that requires that module, and has its
    // own words and fixes for three kinds of error.
    let special = [
        "inconsistent vendoring",
        "updates to go.sum needed",
        "missing go.sum entry",
    ];
    if error.contains('@') || special.iter().any(|text| error.contains(text)) {
        let text = "rgopls: errors of the go command about a module are not built yet";
        server.link.log(Level::Error, text);
        return;
    }
    for (gomod, range) in found {
        report
            .entry(gomod.to_owned())
            .or_default()
            .push(Diagnostic {
                range,
                severity: ERROR,
                source: LIST,
                message: error.to_owned(),
            });
    }
}

/// What the diagnosis of a view gives.
#[derive(Debug, Default)]
pub struct Diagnosis {
    /// What is said of each file.
    pub report: Report,
    /// The URIs of the files it read that the view does not have by
    /// its definition.
    pub read: Vec<Box<str>>,
}

/// What is wrong with the first `go.mod` file of `view` that does not
/// say which packages to load: it cannot be read or parsed, or names
/// no module. gopls's `initialize` takes the first of a Go map.
fn unnamed<W>(server: &Server<W>, view: &View) -> Option<String> {
    view.mod_files().find_map(|gomod| {
        let content = match server.session.read(gomod) {
            Ok(content) => content,
            Err(error) => return Some(error),
        };
        match File::parse(&path(gomod), &content) {
            Err(errors) => Some(errors.to_string()),
            Ok(file) if file.module.is_none() => Some(format!("no module path for {gomod}")),
            Ok(_) => None,
        }
    })
}

/// Loads the packages of `view` as the load with the number `id`, and
/// returns why the view has none: the error of the load with what it
/// says of the `go.mod` files, or else what is wrong with the files
/// that say what to load. gopls's `Snapshot.initialize`.
fn initialize<W: Write + Send>(server: &Server<W>, view: &View, id: u32) -> Option<Failure> {
    let mut report = Report::new();
    let main = if let Some(error) = loading::workspace(server, view, id) {
        of_failure(server, view, &error, &mut report);
        error
    } else {
        let modules = view.definition.modules.as_ref();
        modules.err().cloned().or_else(|| unnamed(server, view))?
    };
    Some(Failure { main, report })
}

/// Loads the packages of the view at `place` if they were not asked
/// for since the files that say what to load last changed: gopls's
/// `awaitLoaded`, for a view that loads nothing.
pub fn await_loaded<W: Write + Send>(server: &mut Server<W>, place: usize) {
    if server.views.get(place).is_none_or(|view| view.loaded) {
        return;
    }
    // gopls counts every load of its process to name it in the log.
    server.loads += 1;
    let Some(view) = server.views.get(place) else {
        return;
    };
    let failure = initialize(server, view, server.loads);
    if let Some(view) = server.views.get_mut(place) {
        view.loaded = true;
        view.failure = failure;
    }
}

/// Diagnoses the view at `place` in full, and loads its packages on
/// the way if it has no load behind it: what gopls's `diagnose` says
/// of the files of the view before it tells the user of an error of
/// the load.
pub fn whole<W: Write + Send>(server: &mut Server<W>, place: usize) -> Report {
    let Some(view) = server.views.get(place) else {
        return Report::new();
    };
    let mut diagnosis = Diagnosis::default();
    of_work(server, view, &mut diagnosis);
    of_mods(server, view, &mut diagnosis.report);
    await_loaded(server, place);
    let Diagnosis { mut report, read } = diagnosis;
    let Some(view) = server.views.get_mut(place) else {
        return report;
    };
    view.read.extend(read);
    // What the load said stands until the next load.
    let said = view.failure.iter().flat_map(|failure| &failure.report);
    for (uri, diagnostics) in said {
        let known = report.entry(uri.clone()).or_default();
        known.extend(diagnostics.iter().cloned());
    }
    report
}
