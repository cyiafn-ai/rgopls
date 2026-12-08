//! A server that plays back what gopls sent when upstream's runner ran a
//! test, and checks that this runner sends what upstream's sent.
//!
//! A transcript has one message a line: `> ` before a message of the
//! editor and `< ` before one of the server, with `$ROOT` for the
//! directory of the sandbox. The crate's `CLAUDE.md` says how the
//! transcripts are recorded.

use std::env;
use std::fs;
use std::io::{self, BufReader, PipeReader, PipeWriter, Write as _};
use std::path::PathBuf;
use std::process;
use std::thread;
use std::time::Duration;

use fake::Editor;
use json::Value;
use jsonrpc::{Message, Reader};

use crate::{Host, Outcome, Setup, Test};

/// A message with the members of every object in order.
fn canonical(body: &[u8]) -> String {
    let mut value = json::parse(body).unwrap();
    value.sort_keys();
    json::to_string(&value)
}

/// `message` without the text of the file, when it opens one.
fn without_text(message: &str) -> Option<String> {
    let mut value = json::parse(message.as_bytes()).unwrap();
    let members = value.as_object_mut()?;
    if members.get("method")?.as_str()? != "textDocument/didOpen" {
        return None;
    }
    let document = members
        .get_mut("params")?
        .as_object_mut()?
        .get_mut("textDocument")?;
    document.as_object_mut()?.insert("text", Value::from(""));
    Some(json::to_string(&value))
}

/// What a replay holds the editor to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    /// The editor sends what upstream's sent.
    Whole,
    /// The files of the test are not those of the recording: the editor
    /// sends what upstream's sent but for the text of the files it opens.
    EditedFiles,
}

/// The id of a message that answers a call, as JSON.
fn answered(body: &[u8]) -> Option<String> {
    match jsonrpc::decode(body).unwrap() {
        Message::Response(response) => Some(response.id.quoted().to_string()),
        Message::Call(_) | Message::Notification(_) => None,
    }
}

/// The server's end of a replay.
struct Replay {
    reader: Reader<BufReader<PipeReader>>,
    output: PipeWriter,
    /// What upstream's editor answered the calls of the server, by id.
    answers: Vec<(String, String)>,
    matching: Match,
}

impl Replay {
    /// Reads what the editor sends up to its next call or notification,
    /// and checks every answer on the way against upstream's.
    fn next_request(&mut self) -> Result<String, String> {
        loop {
            let body = self
                .reader
                .read()
                .map_err(|error| format!("the editor: {error}"))?;
            let body = body.to_vec();
            let Some(id) = answered(&body) else {
                return Ok(canonical(&body));
            };
            let got = canonical(&body);
            let want = self.answers.iter().find(|(known, _)| *known == id);
            if want.is_none_or(|(_, want)| *want != got) {
                return Err(format!(
                    "the editor answered\n  {got}\nupstream's\n  {want:?}"
                ));
            }
        }
    }

    /// Plays `transcript`: sends the server's messages, and waits for
    /// each call and notification of the editor in the order upstream's
    /// editor sent them.
    fn play(&mut self, transcript: &str) -> Result<(), String> {
        for line in transcript.lines() {
            let (direction, body) = line.split_at_checked(2).ok_or("a short line")?;
            if direction == "< " {
                let sent = write!(self.output, "Content-Length: {}\r\n\r\n{body}", body.len());
                sent.map_err(|error| format!("sending: {error}"))?;
                continue;
            }
            if answered(body.as_bytes()).is_some() {
                continue;
            }
            let (mut got, mut want) = (self.next_request()?, canonical(body.as_bytes()));
            if self.matching == Match::EditedFiles {
                got = without_text(&got).unwrap_or(got);
                want = without_text(&want).unwrap_or(want);
            }
            if got != want {
                return Err(format!(
                    "the editor sent\n  {got}\nupstream's sent\n  {want}"
                ));
            }
        }
        Ok(())
    }
}

/// Runs `test` against a replay of `transcript`. The result is how the
/// test ended, with `$ROOT` for the directory of the sandbox in what it
/// reports, and what the replay found wrong with what the editor sent.
pub fn replay(test: &Test<'_>, transcript: &str, matching: Match) -> (Outcome, Result<(), String>) {
    let root = recorded::scratch("marker").unwrap();
    let transcript = transcript.replace("$ROOT", &root.to_string_lossy());
    let answers = transcript.lines().filter_map(|line| {
        let body = line.strip_prefix("> ")?.as_bytes();
        Some((answered(body)?, canonical(body)))
    });
    let answers = answers.collect();
    let setup = Setup {
        root: &root,
        host: Host {
            go_command: crate::GO_MINOR,
            cgo: true,
        },
        timeout: Duration::from_secs(20),
    };
    let mut server = None;
    let outcome = crate::run(test, &setup, |sandbox, config| {
        let (from_editor, to_server) = io::pipe().unwrap();
        let (from_server, to_editor) = io::pipe().unwrap();
        let mut replay = Replay {
            reader: Reader::new(BufReader::new(from_editor)),
            output: to_editor,
            answers,
            matching,
        };
        server = Some(thread::spawn(move || replay.play(&transcript)));
        Editor::connect(sandbox, config, from_server, to_server)
    });
    let played = server.map_or(Ok(()), |server| server.join().unwrap());
    let outcome = match outcome {
        Outcome::Failed(reasons) => {
            let rooted = |reason: &String| reason.replace(&*root.to_string_lossy(), "$ROOT");
            Outcome::Failed(reasons.iter().map(rooted).collect())
        }
        other @ (Outcome::Passed | Outcome::Skipped(_) | Outcome::Unsupported(_)) => other,
    };
    (outcome, played)
}

/// The path of the test that the transcript file `file` is of.
fn test_name(file: &str) -> Option<String> {
    let stem = file.strip_suffix(".jsonl")?;
    Some(format!("{}.txt", stem.replace("__", "/")))
}

/// Replays every transcript in the directory that `RGOPLS_TRANSCRIPTS`
/// names against the vendored tests, and writes how each ended to
/// `replayed.tsv` there. Without the variable there is nothing to replay.
#[test]
fn every_recorded_test_replays() {
    let Ok(dir) = env::var("RGOPLS_TRANSCRIPTS") else {
        return;
    };
    let tests =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../third_party/gopls/marker/testdata");
    let mut files: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    let mut report = String::new();
    for file in &files {
        let Some(name) = test_name(file) else {
            continue;
        };
        let content = fs::read(tests.join(&name)).unwrap();
        let transcript = fs::read_to_string(PathBuf::from(&dir).join(file)).unwrap();
        let test = Test::load(&name, &content).unwrap();
        let line = match replay(&test, &transcript, Match::Whole) {
            (Outcome::Passed, Ok(())) => "pass".to_owned(),
            (Outcome::Unsupported(what), _) => format!("unsupported\t{what}"),
            (outcome, played) => format!("FAIL\t{outcome:?}\t{played:?}"),
        };
        report = format!("{report}{name}\t{line}\n");
    }
    fs::write(PathBuf::from(&dir).join("replayed.tsv"), &report).unwrap();
    let failed = report
        .lines()
        .filter(|line| line.contains("\tFAIL\t"))
        .count();
    assert_eq!(failed, 0, "see replayed.tsv in {dir}");
}

/// Runs every vendored test against the server that `RGOPLS_SERVER`
/// names, with the `go` it should use first in `PATH`, and writes how
/// each ended to the file that `RGOPLS_RESULTS` names, if it names one.
/// The server has to pass the tests of `ported.txt` and no other: it is
/// the list for gopls v0.24.0. Without the first variable there is
/// nothing to run.
#[test]
fn a_real_server_runs_the_tests() {
    let Ok(server) = env::var("RGOPLS_SERVER") else {
        return;
    };
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let tests = manifest.join("../../third_party/gopls/marker/testdata");
    let scratch = recorded::scratch("marker").unwrap();
    let suite = crate::Suite {
        tests: &tests,
        scratch: &scratch,
        only: "",
        jobs: thread::available_parallelism().map_or(4, usize::from),
        host: Host::detect().unwrap(),
        timeout: Duration::from_secs(120),
    };
    let ended = crate::run_all(&suite, || {
        let mut command = process::Command::new(&server);
        command.stderr(process::Stdio::null());
        command
    });
    let ended = ended.unwrap();
    fs::remove_dir_all(&scratch).unwrap();
    if let Ok(results) = env::var("RGOPLS_RESULTS") {
        let lines = ended
            .iter()
            .map(|ended| format!("{}\t{:?}\n", ended.name, ended.outcome));
        fs::write(results, lines.collect::<String>()).unwrap();
    }
    let ported = fs::read_to_string(manifest.join("ported.txt")).unwrap();
    let wrong = crate::against_list(&ported, &ended);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
