//! Runs one test: the body of upstream's `Test`.

use std::path::Path;
use std::time::Duration;

use fake::{Config, Editor, EditorError, Entry, Sandbox, Variable};
use gosyntax::literal::quote;
use json::{Object, Value};

use crate::archive::{Kind, Test};
use crate::args::Args;
use crate::flags::{List, Switch};
use crate::golden::{self, Goldens};
use crate::locate;
use crate::markers::{self, Marker};
use crate::named;
use crate::outcome::{Halt, Outcome};
use crate::run::{Bound, Diagnostic, Mark, Run};
use crate::skip::{self, Host};
use crate::wire;

/// Where and how a test runs.
#[derive(Clone, Copy, Debug)]
pub struct Setup<'a> {
    /// An empty directory for the sandbox. The run deletes it.
    pub root: &'a Path,
    /// The machine.
    pub host: Host,
    /// How long the editor waits for the server before the test fails.
    pub timeout: Duration,
}

/// The titles of the work a server reports, which the runner waits for.
const LOADED: &str = "diagnosing initial workspace load";
const OPENED: &str = "diagnosing opened files";

/// A server that a test runs against.
#[derive(Debug)]
pub struct Server {
    /// The editor that is connected to it.
    pub editor: Editor,
    /// The host and port it answers the Model Context Protocol on, when
    /// the test asks for that.
    pub mcp: Option<String>,
}

/// Who upstream's test says it is when it connects to the MCP server.
const CLIENT: [&str; 2] = ["test", "v1.0.0"];

/// The files of one kind, named without `prefix`.
fn entries<'a>(test: &'a Test<'_>, kind: Kind, prefix: &str) -> Vec<Entry<'a>> {
    let entry = |file: &'a txtar::File<'_>| Entry {
        name: file.name.strip_prefix(prefix).unwrap_or(&file.name),
        data: &file.data,
    };
    test.files(kind).map(entry).collect()
}

/// The sandbox of the test, with the `go.sum` files it asks for.
fn sandbox(test: &Test<'_>, root: &Path) -> Result<Sandbox, String> {
    let (files, proxy) = (
        entries(test, Kind::Source, ""),
        entries(test, Kind::Proxy, "proxy/"),
    );
    let sandbox = Sandbox::new(root, &files, &proxy);
    let sandbox = sandbox.map_err(|error| format!("making the sandbox: {error}"))?;
    let off = Variable {
        name: "GOWORK".to_owned(),
        value: "off".to_owned(),
    };
    for dir in test.flags.list(List::WriteSumfile) {
        let listed = sandbox.run_go(
            dir,
            &["list", "-mod=mod", "./..."],
            std::slice::from_ref(&off),
        );
        let output = listed.map_err(|error| format!("running go list in {dir}: {error}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("go list in {dir} failed: {stderr}"));
        }
    }
    Ok(sandbox)
}

/// The settings of the test, with the short delay before diagnostics
/// that every marker test has unless it sets its own.
fn settings(test: &Test<'_>) -> Value<'static> {
    let mut settings = test
        .settings
        .as_object()
        .cloned()
        .unwrap_or_else(Object::new);
    if settings.get("diagnosticsDelay").is_none() {
        settings.insert("diagnosticsDelay", Value::from("10ms"));
    }
    Value::Object(settings)
}

/// Runs `test` against the server that `connect` connects an editor to.
/// `connect` is told whether the test has the flag `-mcp`, and then the
/// server has to answer the Model Context Protocol too.
pub fn run<F>(test: &Test<'_>, setup: &Setup<'_>, connect: F) -> Outcome
where
    F: FnOnce(&Sandbox, &Config<'_>, bool) -> Result<Server, EditorError>,
{
    if let Some(reason) = skip::reason(test, setup.host) {
        return Outcome::Skipped(reason);
    }
    let sandbox = match sandbox(test, setup.root) {
        Ok(sandbox) => sandbox,
        Err(error) => return Outcome::Failed(vec![error]),
    };
    let settings = settings(test);
    let config = Config {
        settings: &settings,
        capabilities: test.capabilities(),
        env: &test.env,
        timeout: setup.timeout,
    };
    let mut errors = match connect(&sandbox, &config, test.flags.is_on(Switch::Mcp)) {
        Ok(server) => session(test, &sandbox, server, setup.timeout),
        Err(error) => vec![format!("connecting: {error}")],
    };
    if let Err(error) = sandbox.remove() {
        errors.push(format!("deleting the sandbox: {error}"));
    }
    if errors.is_empty() {
        Outcome::Passed
    } else {
        Outcome::Failed(errors)
    }
}

/// Plays the test in a connected editor and closes it. This returns why
/// the test fails.
fn session(test: &Test<'_>, sandbox: &Sandbox, server: Server, timeout: Duration) -> Vec<String> {
    let Server { editor, mcp } = server;
    let mut run = Run {
        test,
        workdir: sandbox.workdir().to_string_lossy().into_owned(),
        editor,
        tools: None,
        values: Vec::new(),
        diagnostics: Vec::new(),
        extra: Vec::new(),
        goldens: Goldens::default(),
        errors: Vec::new(),
    };
    for name in ["builtin", "unsafe"] {
        let pseudo = protocol::Location {
            uri: format!("file:///pseudo/{name}/{name}.go"),
            ..protocol::Location::default()
        };
        run.values
            .push((name.to_uppercase(), Bound::Location(pseudo)));
    }
    let [name, version] = CLIENT;
    let client = mcp::Client {
        name,
        version,
        timeout,
    };
    let tools = mcp.as_deref().map(|address| (client, address));
    if let Err(Halt::Error(error) | Halt::Fatal(error)) = play(&mut run, tools) {
        run.errors.push(error);
    }
    let Run {
        editor, mut errors, ..
    } = run;
    if let Err(error) = editor.close() {
        errors.push(format!("closing the editor: {error}"));
    }
    errors
}

/// The steps of a test, up to the first that stops it. `tools` is who
/// connects to the server's MCP tools and where, in a test that asks
/// for them. Upstream connects once the server has loaded the
/// workspace.
fn play(run: &mut Run<'_>, tools: Option<(mcp::Client<'_>, &str)>) -> Result<(), Halt> {
    run.editor
        .wait_until(LOADED, |state| state.completed(LOADED) == 1)?;
    if let Some(shown) = run.editor.state().shown_messages().first() {
        return Err(Halt::Fatal(format!("the server showed: {}", shown.message)));
    }
    if let Some((client, address)) = tools {
        let session = client.connect(address);
        let session = session
            .map_err(|error| Halt::Fatal(format!("fail to connect to mcp server: {error}")))?;
        run.tools = Some(session);
    }
    let mut names: Vec<&str> = run
        .test
        .files(Kind::Source)
        .map(|file| &*file.name)
        .collect();
    names.sort_unstable();
    for name in &names {
        run.editor.open_file(name)?;
    }
    diagnose(run, &names)?;
    let mut actions = Vec::new();
    for placed in &run.test.notes {
        let Some(file) = run.test.archive.files.get(placed.file) else {
            continue;
        };
        let mark = Mark {
            file,
            note: &placed.note,
        };
        match markers::find(&mark.note.name) {
            Marker::Value(binding) => bind(run, &mark, binding)?,
            Marker::Action(action, allowed) => actions.push((mark, action, allowed)),
            Marker::Extra => run.extra.push(mark),
        }
    }
    for (mark, action, allowed) in actions {
        named::unexpected(run, &mark, allowed);
        let done = action(run, &mark, &mut Args::new(mark.note, 0));
        report(run, &mark, done)?;
    }
    finish(run)
}

/// Reports a marker that stopped with an error, and passes on one that
/// stops the test.
fn report(run: &mut Run<'_>, mark: &Mark<'_>, done: Result<(), Halt>) -> Result<(), Halt> {
    match done {
        Err(Halt::Error(error)) => {
            run.error(mark, &error);
            Ok(())
        }
        done => done,
    }
}

/// Runs a value marker and binds its first argument to the result.
fn bind<'t>(run: &mut Run<'t>, mark: &Mark<'t>, binding: markers::Binding) -> Result<(), Halt> {
    let mut args = Args::new(mark.note, 0);
    let bound = args.ident().and_then(|id| {
        if let Some(bound) = run.value(id) {
            let kind = bound.rebound_type();
            return Err(Halt::Error(format!("{id} already declared as {kind}")));
        }
        Ok((id, binding(run, mark, &mut args)?))
    });
    let bound = bound.map(|(id, value)| run.values.push((id.to_owned(), value)));
    report(run, mark, bound)
}

/// Collects the diagnostics of the open files: the server is asked for
/// them if it says it answers that, and otherwise the ones it published
/// once it is done with the files are taken.
fn diagnose(run: &mut Run<'_>, names: &[&str]) -> Result<(), Halt> {
    let pulls = run.editor.server_capabilities().get("diagnosticProvider");
    let mut found = Vec::new();
    if pulls.is_some_and(|provider| !provider.is_null()) {
        let is_go = |name: &&&str| {
            Path::new(name)
                .extension()
                .is_some_and(|extension| extension == "go")
        };
        for name in names.iter().filter(is_go) {
            let uri = run.editor.uri(name);
            let params = Value::from([("textDocument", wire::document(&uri))]);
            let report = run
                .call("textDocument/diagnostic", &params)?
                .map_err(Halt::Fatal)?;
            found.push((uri, report.get("items").cloned().unwrap_or_default()));
        }
    } else {
        let opened = u64::try_from(run.editor.opened()).unwrap_or(u64::MAX);
        run.editor
            .wait_until(OPENED, |state| state.completed(OPENED) >= opened)?;
        for (uri, params) in run.editor.state().published() {
            let diagnostics = params.get("diagnostics").cloned().unwrap_or_default();
            found.push((uri.to_owned(), diagnostics));
        }
    }
    for (uri, diagnostics) in found {
        let diagnostics = diagnostics.as_array().unwrap_or_default();
        run.diagnostics
            .extend(diagnostics.iter().filter_map(|diagnostic| {
                Some(Diagnostic {
                    uri: uri.clone(),
                    range: wire::range_of(diagnostic.get("range")?)?,
                    message: diagnostic.get("message")?.as_str()?.to_owned(),
                    raw: diagnostic.clone(),
                })
            }));
    }
    Ok(())
}

/// The checks after the last marker: no diagnostic and no note is left
/// over, the server logged no error, and the expected output is all used.
fn finish(run: &mut Run<'_>) -> Result<(), Halt> {
    if !run.test.flags.is_on(Switch::IgnoreExtraDiags) {
        for diagnostic in std::mem::take(&mut run.diagnostics) {
            let Diagnostic {
                uri,
                range,
                message,
                ..
            } = diagnostic;
            let place = locate::show(run, &protocol::Location { uri, range });
            let message = quote(&message);
            run.errors
                .push(format!("{place}: unexpected diagnostic: {message}"));
        }
    }
    let extra = std::mem::take(&mut run.extra);
    for (index, mark) in extra.iter().enumerate() {
        let same = |other: &&Mark<'_>| {
            (&other.file.name, &other.note.name) == (&mark.file.name, &mark.note.name)
        };
        if extra.iter().take(index).any(|earlier| same(&earlier)) {
            continue;
        }
        let (file, count) = (&mark.file.name, extra.iter().filter(same).count());
        let name = quote(&mark.note.name);
        run.errors
            .push(format!("{file}: {count} unused {name} markers"));
    }
    if !run.test.flags.is_on(Switch::ErrorsOk) {
        let opened = u64::try_from(run.editor.opened()).unwrap_or(u64::MAX);
        run.editor
            .wait_until(OPENED, |state| state.completed(OPENED) >= opened)?;
        if let Some(log) = run.editor.state().logs().iter().find(|log| log.level == 1) {
            return Err(Halt::Fatal(format!(
                "the server logged an error: {}",
                log.message
            )));
        }
    }
    if run.errors.is_empty() {
        let wrong = golden::unchanged(run);
        run.errors.extend(wrong);
    }
    Ok(())
}
