//! A server that plays back what gopls sent when upstream's runner ran a
//! test, and checks that this runner sends what upstream's sent.
//!
//! A transcript has one message a line, after who sent it and a space:
//! `>` is the editor and `<` the server, `mcp>` the client of the
//! server's MCP tools and `mcp<` those tools. `$ROOT` stands for the
//! directory of the sandbox. The crate's `CLAUDE.md` says how the
//! transcripts are recorded. A test can add a line of `answered` and an
//! id: there the server goes on only once the editor has answered the
//! call of that id.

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
use mcp::{Script, Stub};

use crate::{Host, Outcome, Server, Setup, Test};

/// How long a replay and the test it serves wait for each other.
const PATIENCE: Duration = Duration::from_secs(20);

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

/// What the editor sent.
enum Sent {
    /// A call or a notification, with the members of every object in
    /// order.
    Request(String),
    /// An answer to the call with this id, which is JSON.
    Answer(String),
}

/// The server's end of a replay.
struct Replay {
    reader: Reader<BufReader<PipeReader>>,
    output: PipeWriter,
    /// What upstream's editor answered the calls of the server, by id.
    answers: Vec<(String, String)>,
    matching: Match,
    /// The server's MCP tools, in a test that asks for them.
    tools: Option<Stub>,
}

impl Replay {
    /// Reads the next message of the editor. An answer is checked
    /// against upstream's.
    fn take(&mut self) -> Result<Sent, String> {
        let body = self
            .reader
            .read()
            .map_err(|error| format!("the editor: {error}"))?;
        let body = body.to_vec();
        let got = canonical(&body);
        let Some(id) = answered(&body) else {
            return Ok(Sent::Request(got));
        };
        let want = self.answers.iter().find(|(known, _)| *known == id);
        if want.is_none_or(|(_, want)| *want != got) {
            return Err(format!(
                "the editor answered\n  {got}\nupstream's\n  {want:?}"
            ));
        }
        Ok(Sent::Answer(id))
    }

    /// Waits for the call or notification that upstream's editor sent
    /// as `body`, and checks every answer on the way.
    fn request(&mut self, body: &str) -> Result<(), String> {
        if answered(body.as_bytes()).is_some() {
            return Ok(());
        }
        let mut got = loop {
            if let Sent::Request(request) = self.take()? {
                break request;
            }
        };
        let mut want = canonical(body.as_bytes());
        if self.matching == Match::EditedFiles {
            got = without_text(&got).unwrap_or(got);
            want = without_text(&want).unwrap_or(want);
        }
        if got != want {
            return Err(format!(
                "the editor sent\n  {got}\nupstream's sent\n  {want}"
            ));
        }
        Ok(())
    }

    /// Waits for the editor to answer the call `id` of the server.
    fn answer(&mut self, id: &str) -> Result<(), String> {
        loop {
            match self.take()? {
                Sent::Answer(answered) if answered == id => return Ok(()),
                Sent::Answer(_) => {}
                Sent::Request(request) => {
                    return Err(format!("the editor sent\n  {request}\nand no answer"));
                }
            }
        }
    }

    /// Waits for the message that upstream's client posted to the MCP
    /// tools as `body`.
    fn posted(&self, body: &str) -> Result<(), String> {
        let posted = self.tools.as_ref().and_then(|tools| tools.posted(PATIENCE));
        let got = posted.map(|posted| canonical(&posted));
        let want = canonical(body.as_bytes());
        if got.as_ref() != Some(&want) {
            return Err(format!(
                "the client posted\n  {got:?}\nupstream's posted\n  {want}"
            ));
        }
        Ok(())
    }

    /// Plays `transcript`: sends the messages of the server and of its
    /// MCP tools, and waits for each call and notification of the editor
    /// and each message the client posts, in the order upstream's sent
    /// them.
    fn play(&mut self, transcript: &str) -> Result<(), String> {
        for line in transcript.lines() {
            let (sender, body) = line.split_once(' ').ok_or("a short line")?;
            match sender {
                "<" => {
                    let sent = write!(self.output, "Content-Length: {}\r\n\r\n{body}", body.len());
                    sent.map_err(|error| format!("sending: {error}"))?;
                }
                ">" => self.request(body)?,
                "mcp>" => self.posted(body)?,
                "mcp<" => self
                    .tools
                    .iter()
                    .for_each(|tools| tools.send(body.as_bytes())),
                "answered" => self.answer(body)?,
                other => return Err(format!("a line of {other}")),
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
        timeout: PATIENCE,
    };
    let mut server = None;
    let outcome = crate::run(test, &setup, |sandbox, config, mcp| {
        let (from_editor, to_server) = io::pipe().unwrap();
        let (from_server, to_editor) = io::pipe().unwrap();
        let tools = mcp.then(|| Stub::start(Script::default()).unwrap());
        let mcp = tools.as_ref().map(|tools| tools.address().to_owned());
        let mut replay = Replay {
            reader: Reader::new(BufReader::new(from_editor)),
            output: to_editor,
            answers,
            matching,
            tools,
        };
        server = Some(thread::spawn(move || replay.play(&transcript)));
        let editor = Editor::connect(sandbox, config, from_server, to_server)?;
        Ok(Server { editor, mcp })
    });
    let played = server.map_or(Ok(()), |server| server.join().unwrap());
    let outcome = match outcome {
        Outcome::Failed(reasons) => {
            let rooted = |reason: &String| reason.replace(&*root.to_string_lossy(), "$ROOT");
            Outcome::Failed(reasons.iter().map(rooted).collect())
        }
        other @ (Outcome::Passed | Outcome::Skipped(_)) => other,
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
