//! The views chosen and the build constraints kept, against what gopls
//! answers for the same.

use std::fmt::Write as _;

use gosyntax::literal::{quote, quote_bytes};
use json::Value;

use super::super::table::PORTS;
use super::super::{Build, Definition, Folder, GoEnv, Workspace, constraint_file};
use super::memory::Memory;
use crate::kind::Kind;
use crate::settings::Settings;

/// gopls's views for the cases of its own test and for more.
/// `tools/gofixtures/record.sh seeds` writes them.
const VIEWS: &[u8] = include_bytes!("views.tsv");

/// What gopls keeps of files with build constraints, and the ports it
/// takes each to be for. `tools/gofixtures/record.sh seeds` writes them.
const CONSTRAINTS: &[u8] = include_bytes!("constraints.tsv");

/// What makes an answer of the input of a record.
type Answer = fn(&[u8]) -> String;

/// The build of the gopls that recorded: on Linux, on `amd64`, with
/// nothing in its environment.
fn recorder() -> Build {
    Build::of(("linux", "amd64"), |_| None)
}

/// The text of the member `key` of `value`, or none.
fn text<'a>(value: &'a Value<'_>, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// The texts in the array that is the member `key` of `value`.
fn texts<'a>(value: &'a Value<'_>, key: &str) -> Vec<&'a str> {
    let items = value.get(key).and_then(Value::as_array).unwrap_or_default();
    items.iter().filter_map(Value::as_str).collect()
}

/// The folder that the recorder wrote as `value`.
fn folder(value: &Value<'_>) -> Folder {
    let mut settings = Settings::default();
    let flags = [
        ("zeroConfig", "zeroConfig"),
        ("includeReplace", "includeReplaceInWorkspace"),
    ];
    for (key, setting) in flags {
        let on = value.get(key).cloned().unwrap_or(Value::Null);
        assert_eq!(settings.set(&[(setting, on)].into()), None);
    }
    let env = value.get("env").cloned().unwrap_or(Value::Null);
    Folder {
        dir: text(value, "dir").to_owned(),
        settings,
        env: GoEnv {
            goos: text(&env, "GOOS").to_owned(),
            goarch: text(&env, "GOARCH").to_owned(),
            gopath: text(&env, "GOPATH").to_owned(),
            go111module: text(&env, "GO111MODULE").to_owned(),
            gowork: text(&env, "GOWORK").to_owned(),
            driver: text(&env, "GOPACKAGESDRIVER").to_owned(),
            ..GoEnv::default()
        },
    }
}

/// The tree and the open files that the recorder wrote in `case`.
fn memory(case: &Value<'_>) -> Memory {
    let mut memory = Memory::default();
    if let Some(Value::Object(files)) = case.get("files") {
        for (path, content) in files.iter() {
            let content = content.as_str().unwrap_or_default();
            memory.files.insert(path.to_owned(), content.into());
        }
    }
    let overlays = case.get("overlays").and_then(Value::as_array);
    for overlay in overlays.unwrap_or_default() {
        let part = |index: usize| {
            overlay
                .at(index)
                .and_then(Value::as_str)
                .unwrap_or_default()
        };
        let open = (Kind::of_language(part(1)), part(2).into());
        memory.open.insert(part(0).to_owned(), open);
    }
    memory
}

/// `view` as the recorder writes one of gopls.
fn shown(view: &Definition) -> String {
    let Definition {
        folder,
        kind,
        root,
        gomod,
        gowork,
        ..
    } = view;
    let kind = kind.name();
    let mut out = format!("view {folder} {kind}\n root {root}\n gomod {gomod}\n gowork {gowork}\n");
    match &view.modules {
        Ok(modules) => modules
            .iter()
            .for_each(|module| writeln!(out, " mod {module}").unwrap()),
        Err(wrong) => writeln!(out, " err {}", quote(wrong)).unwrap(),
    }
    for added in view.env_overlay() {
        writeln!(out, " env {added}").unwrap();
    }
    out
}

/// The views chosen for the case that `input` is the JSON of, and
/// where each probe is, as the recorder writes them for gopls.
fn views(input: &[u8]) -> String {
    let Ok(case) = json::parse(input) else {
        return "the input is no JSON".to_owned();
    };
    let memory = memory(&case);
    let folders = case.get("folders").and_then(Value::as_array);
    let folders: Vec<Folder> = folders.unwrap_or_default().iter().map(folder).collect();
    let build = recorder();
    let workspace = Workspace {
        source: &memory,
        build: &build,
        folders: &folders.iter().collect::<Vec<&Folder>>(),
    };
    let views = workspace.select(&texts(&case, "open"));
    let mut out: String = views.iter().map(shown).collect();
    for probe in texts(&case, "probes") {
        let relevant = workspace.relevant(probe, &views);
        let matching = workspace.matching(probe, &views, &relevant);
        let matching = matching.map_or_else(|| "-".to_owned(), |view| view.to_string());
        let relevant: Vec<String> = relevant.iter().map(usize::to_string).collect();
        let relevant = relevant.join(",");
        writeln!(out, "probe {probe} relevant={relevant} match={matching}").unwrap();
    }
    out
}

/// What is kept of the file that `input` is the JSON of, and the ports
/// it is for, as the recorder writes them for gopls.
fn constraints(input: &[u8]) -> String {
    let Ok(file) = json::parse(input) else {
        return "the input is no JSON".to_owned();
    };
    let Some(kind) = Kind::of_language(text(&file, "lang")).and_then(Kind::built) else {
        return "-".to_owned();
    };
    let kept = constraint_file(kind, text(&file, "text").as_bytes());
    let build = recorder();
    let mut judge = build.judge(text(&file, "path"), &kept);
    let extra = texts(&file, "extra");
    let extra = extra
        .iter()
        .map(|port| port.split_once('/').unwrap_or_default());
    let marks =
        extra.chain(PORTS.iter().copied()).map(
            |(goos, goarch)| {
                if judge.is_for(goos, goarch) { '1' } else { '0' }
            },
        );
    let marks: String = marks.collect();
    format!("{}\n{marks}", quote_bytes(&kept))
}

#[test]
fn views_are_chosen_as_gopls_chooses_them() {
    assert_eq!(recorded::compare(VIEWS, views), Ok(53));
}

#[test]
fn build_constraints_are_kept_and_judged_as_in_gopls() {
    assert_eq!(recorded::compare(CONSTRAINTS, constraints), Ok(41));
}

/// Compares with the answers gopls gave for inputs made up at random,
/// when `variable` names a file of at least `least` of them.
fn agrees_on(variable: &str, answer: Answer, least: usize) {
    let Some(recorded) = recorded::file(variable).unwrap() else {
        return;
    };
    let count = recorded::compare(&recorded, answer).unwrap();
    assert!(count > least, "only {count} records");
}

/// Compares with the file `record.sh views` wrote, when `RGOPLS_VIEWS`
/// names it.
#[test]
fn views_agree_with_gopls_on_recorded_workspaces() {
    agrees_on("RGOPLS_VIEWS", views, 200_000);
}

/// Compares with the file `record.sh constraints` wrote, when
/// `RGOPLS_CONSTRAINTS` names it.
#[test]
fn constraints_agree_with_gopls_on_recorded_files() {
    agrees_on("RGOPLS_CONSTRAINTS", constraints, 300_000);
}
