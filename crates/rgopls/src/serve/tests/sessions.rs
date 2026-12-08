//! Whole sessions, and what gopls does in them, as
//! `../../../tools/gofixtures` records it: the steps an editor takes,
//! each with the number of messages that come back after it, and those
//! messages with the exit code and the standard error.

use std::io::{self, Read};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use gosyntax::literal::{quote, unquote};
use json::Value;
use recorded::Wire;

use super::super::{Setup, run};
use crate::cli::Exit;

/// How long the server gets to send a message or to end. It is far more
/// than it needs, so that a server that sends too little fails a test
/// instead of stopping it.
pub(super) const LIMIT: Duration = Duration::from_secs(5);

/// What stands in for a message that did not come.
const SILENCE: &str = "nothing came";

/// The time of every log message of a session here, which is the time
/// the recorder puts in place of gopls's.
const NOW: Duration = Duration::from_secs(1_136_214_245);

/// The editor's end of the server's input: the server reads what was
/// sent here, and the end of it once this end is dropped.
struct Input {
    sent: Receiver<Vec<u8>>,
    /// What was sent and not read yet.
    held: Vec<u8>,
}

impl Read for Input {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.held.is_empty() {
            self.held = self.sent.recv().unwrap_or_default();
        }
        let count = self.held.len().min(buf.len());
        for (to, from) in buf.iter_mut().zip(self.held.drain(..count)) {
            *to = from;
        }
        Ok(count)
    }
}

/// `body` behind its header.
pub(super) fn framed(body: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

/// The member `name` of the message `body`.
fn member<'a>(body: &'a Value<'_>, name: &str) -> Option<&'a Value<'a>> {
    body.get(name).filter(|value| **value != Value::Null)
}

/// Whether the message `body` with the method `method` says that work
/// is over: by its token, or to the user of an editor without them.
fn ends(method: Option<&str>, body: &str) -> bool {
    match method {
        Some("$/progress") => body.contains(r#""value":{"kind":"end""#),
        Some("window/showMessage") => body.contains(r#""params":{"type":3,"#),
        _ => false,
    }
}

/// What the server sent after the step `sent`, in the order of the
/// recorder: the answer to the step if it is a cancellation, then the
/// other answers, then everything that neither ends work nor logs, then
/// the ends of work in the order of their text, then the log messages.
fn ordered(sent: &str, got: Vec<String>) -> Vec<String> {
    let step = json::parse(sent.as_bytes()).unwrap_or_default();
    let cancels = member(&step, "method").and_then(Value::as_str) == Some("$/cancelRequest");
    let mut places = [const { Vec::new() }; 5];
    let [early, answers, first, over, logs] = &mut places;
    for body in got {
        let message = json::parse(body.as_bytes()).unwrap_or_default();
        let method = member(&message, "method").and_then(Value::as_str);
        let place = match method {
            Some("window/logMessage") => &mut *logs,
            None if cancels && message.get("id") == step.get("id") => &mut *early,
            None => &mut *answers,
            _ if ends(method, &body) => &mut *over,
            _ => &mut *first,
        };
        place.push(body);
    }
    over.sort();
    places.concat().iter().map(|body| quote(body)).collect()
}

/// `body` with the place of its token instead of the token, if it has
/// one that the server made up: `$1` for the first of `tokens`, which
/// are those of the session so far, and a new one joins them.
fn named(body: String, tokens: &mut Vec<String>) -> String {
    const OPENS: &str = "\"token\":\"";
    let token = body.split_once(OPENS).and_then(|(before, rest)| {
        let (token, after) = rest.split_once('"')?;
        let made_up = !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_digit());
        made_up.then_some((before, token, after))
    });
    let Some((before, token, after)) = token else {
        return body;
    };
    let known = tokens.iter().position(|known| known == token);
    let place = known.unwrap_or_else(|| {
        tokens.push(token.to_owned());
        tokens.len() - 1
    });
    format!("{before}{OPENS}${}\"{after}", place + 1)
}

/// The next `count` messages of the server, without their headers.
fn take(from: &Receiver<Vec<u8>>, count: usize) -> Vec<String> {
    let mut got = Vec::new();
    for _ in 0..count {
        let Ok(frame) = from.recv_timeout(LIMIT) else {
            got.push(SILENCE.into());
            break;
        };
        let text = String::from_utf8_lossy(&frame);
        let body = text
            .split_once("\r\n\r\n")
            .map_or("no header", |(_, body)| body);
        got.push(body.to_owned());
    }
    got
}

/// A server, and the editor's ends of it.
pub(super) struct Session {
    /// Where the server reads from, until the editor closes it.
    to_server: Option<Sender<Vec<u8>>>,
    pub(super) from_server: Receiver<Vec<u8>>,
    /// How the server ended, once it has.
    verdict: Receiver<Exit>,
}

impl Session {
    /// Starts a server.
    pub(super) fn start() -> Self {
        let (to_server, sent) = mpsc::channel();
        // The server writes a message behind its header with one call,
        // so every buffer from this writer is one message.
        let (output, from_server) = Wire::new();
        let (done, verdict) = mpsc::channel();
        let setup = Setup {
            executable: "$GOPLS".into(),
            now: || UNIX_EPOCH + NOW,
        };
        let held = Vec::new();
        thread::spawn(move || done.send(run(Input { sent, held }, output, setup)));
        Self {
            to_server: Some(to_server),
            from_server,
            verdict,
        }
    }

    /// Sends `bytes` to the server and returns its next `count`
    /// messages.
    pub(super) fn step(&self, bytes: Vec<u8>, count: usize) -> Vec<String> {
        let sent = self.to_server.as_ref().map(|to| to.send(bytes));
        assert_eq!(sent, Some(Ok(())));
        take(&self.from_server, count)
    }

    /// How the server ends, with its input closed first if `closes`.
    pub(super) fn end(&mut self, closes: bool) -> Exit {
        if closes {
            self.to_server = None;
        }
        self.verdict.recv_timeout(LIMIT).unwrap_or_else(|_| Exit {
            code: u8::MAX,
            out: String::new(),
            err: "the server did not end".into(),
        })
    }
}

/// Plays the session in `input` to a server and returns what it did, in
/// the form the recorder writes for gopls.
fn answer(input: &[u8]) -> String {
    let input = str::from_utf8(input).unwrap();
    let mut session = Session::start();
    let (mut lines, mut tokens) = (Vec::new(), Vec::new());
    let mut closes = false;
    for line in input.lines() {
        let mut words = line.splitn(3, ' ');
        let (kind, count, body) = (words.next(), words.next(), words.next());
        let (Some(count), Some(body)) = (count, body) else {
            closes = kind == Some("close");
            break;
        };
        let body = unquote(body).unwrap();
        let bytes = if kind == Some("raw") {
            body.as_bytes().to_vec()
        } else {
            framed(&body)
        };
        let count: usize = count.parse().unwrap();
        let got = session.step(bytes, count);
        // A server that said too little once is not waited for again.
        let silent = got.len() < count || got.last().is_some_and(|last| last == SILENCE);
        let got = got.into_iter().map(|body| named(body, &mut tokens));
        lines.push(ordered(&body, got.collect()).join(" "));
        if silent {
            break;
        }
    }
    let exit = session.end(closes);
    let more = session.from_server.try_iter().map(|_| "more came".into());
    lines.extend(more.collect::<Vec<String>>());
    lines.push(format!("exit {}\nerr {}", exit.code, quote(&exit.err)));
    lines.join("\n")
}

/// Every seed of the recorder about the session itself gets the answer
/// of gopls. `record.sh seeds` writes the file.
#[test]
fn the_seeds_get_the_answers_of_gopls() {
    let recorded = include_bytes!("sessions.tsv");
    // A session that goes wrong is waited for, so they run side by side.
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(103));
}

/// So does every seed about the settings: those an editor sends with
/// `initialize`, and those the server asks for when they change.
#[test]
fn the_seeds_with_settings_get_the_answers_of_gopls() {
    let recorded = include_bytes!("settings.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(55));
}

/// And every seed about the work gopls tells an editor of, which is
/// under a token that the editor makes or by messages for its user.
#[test]
fn the_seeds_with_progress_get_the_answers_of_gopls() {
    let recorded = include_bytes!("progress.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(22));
}

/// With `RGOPLS_SESSIONS` naming the file that `record.sh sessions`
/// writes, every session there goes as it went with gopls.
#[test]
fn sessions_agree_with_gopls() {
    let count = recorded::compare_file("RGOPLS_SESSIONS", answer).unwrap();
    assert!(count.is_none_or(|count| count > 12_000), "{count:?}");
}

/// A message with the method `method`, as a call if it has an `id`.
pub(super) fn request(id: Option<i64>, method: &str) -> String {
    let id = id.map_or_else(String::new, |id| format!("\"id\":{id},"));
    format!("{{\"jsonrpc\":\"2.0\",{id}\"method\":\"{method}\"}}")
}

/// The editor's answer `null` to the call `id` of the server.
pub(super) fn done(id: i64) -> Vec<u8> {
    framed(&format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":null}}"
    ))
}

/// The recorder sends gopls nothing while it waits for an answer,
/// because gopls answers what has piled up in an order of its own
/// choosing. Here the order is that of arrival.
#[test]
fn requests_wait_behind_one_that_waits_for_the_editor() {
    let mut session = Session::start();
    let registers = session.step(framed(&request(None, "initialized")), 1);
    assert!(
        registers.concat().contains("didChangeWatchedFiles"),
        "{registers:?}"
    );
    let waiting = [
        request(Some(6), "nonesuch"),
        r#"{"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":6}}"#.into(),
        request(Some(7), "x"),
        request(Some(8), "shutdown"),
        request(Some(9), "initialize"),
    ];
    for body in waiting {
        assert_eq!(session.step(framed(&body), 0), [""; 0]);
    }
    let registers = session.step(done(1), 1);
    assert!(
        registers.concat().contains("didChangeConfiguration"),
        "{registers:?}"
    );
    let answers = session.step(done(2), 5);
    let want = [
        // gopls does not look at a request that was cancelled before its
        // turn, not even at whether it has the method.
        r#"{"jsonrpc":"2.0","error":{"code":-32800,"message":"JSON RPC cancelled"},"id":6}"#,
        r#"{"jsonrpc":"2.0","error":{"code":-32601,"message":"JSON RPC method not found: \"x\""},"id":7}"#,
        r#"{"jsonrpc":"2.0","method":"window/logMessage","params":{"type":3,"message":"2006/01/02 15:04:05 Shutdown session\n\tshutdown_session=1\n"}}"#,
        r#"{"jsonrpc":"2.0","result":null,"id":8}"#,
        r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"JSON RPC invalid request: initialize called while server in shutDown state"},"id":9}"#,
    ];
    assert_eq!(answers, want);
    assert_eq!(session.end(true).code, 0);
}

/// gopls dies of a completion item whose `textEdit` has one of the two
/// ranges of an `InsertReplaceEdit`: its decoder follows a nil pointer.
/// No recording can hold that. The server here carries on to the
/// method, which gopls does not have, and the session goes on.
#[test]
fn the_parameters_that_kill_gopls_reach_the_method() {
    let mut session = Session::start();
    let range = r#"{"start":{"line":1,"character":2},"end":{"line":1,"character":3}}"#;
    for (id, edit) in [(1, "insert"), (2, "replace")] {
        let body = format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"completionItem/resolve","params":{{"label":"x","textEdit":{{"newText":"n","{edit}":{range}}}}}}}"#
        );
        let want = format!(
            r#"{{"jsonrpc":"2.0","error":{{"code":-32601,"message":"JSON RPC method not found: \"ResolveCompletionItem\" not yet implemented"}},"id":{id}}}"#
        );
        assert_eq!(session.step(framed(&body), 1), [want]);
    }
    assert_eq!(
        session.step(framed(&request(Some(3), "shutdown")), 3).len(),
        3
    );
    assert_eq!(session.end(true).code, 0);
}

/// gopls dies of a signal when its output is a closed pipe. Here the
/// server ends with the error.
#[test]
fn a_closed_output_ends_the_server() {
    let mut session = Session::start();
    session.from_server = mpsc::channel().1;
    let sent = session
        .to_server
        .as_ref()
        .map(|to| to.send(framed(&request(Some(1), "x"))));
    assert_eq!(sent, Some(Ok(())));
    let exit = session.end(false);
    assert_eq!((exit.code, &*exit.err), (2, "gopls: broken pipe\n"));
}

/// `exit` is the last thing a server does: what comes after it is
/// neither answered nor does it change how the server ends.
#[test]
fn nothing_is_handled_after_exit() {
    let mut session = Session::start();
    assert_eq!(session.step(framed(&request(Some(1), "exit")), 0), [""; 0]);
    assert_eq!(session.end(false).code, 1);
    let asked = r#"{"jsonrpc":"2.0","id":4,"method":"$/cancelRequest","params":{"id":1}}"#;
    let later = [
        request(Some(2), "shutdown"),
        request(Some(3), "x"),
        // The thread that reads answers this one itself, while it reads.
        asked.into(),
    ];
    let to_server = session.to_server.take().unwrap();
    for body in later {
        // The server may have stopped reading, and then nothing is sent.
        if to_server.send(framed(&body)).is_err() {
            break;
        }
    }
    thread::sleep(Duration::from_millis(20));
    assert_eq!(session.from_server.try_iter().count(), 0);
}

/// The threads of a server end when its input does, and let go of its
/// output: a program that runs a server in a thread gets both back.
#[test]
fn the_server_lets_go_of_its_output_when_the_input_ends() {
    let mut session = Session::start();
    let answers = session.step(framed(&request(Some(1), "x")), 1);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(session.end(true).code, 0);
    let more = session.from_server.recv_timeout(LIMIT);
    assert_eq!(more, Err(RecvTimeoutError::Disconnected));
}

/// Plays a session in which the call `method` waits for the editor,
/// after the editor answered `answered` of the server's calls, and the
/// input then breaks. It returns how the server ended.
fn broken_while_waiting(method: &str, answered: i64) -> (u8, String) {
    let mut session = Session::start();
    let asked = session.step(framed(&request(Some(9), method)), 1);
    // Without this a server that does not ask is waited for every time.
    assert!(asked.concat().contains("\"id\":1}"), "{asked:?}");
    for id in 1..=answered {
        assert_eq!(session.step(done(id), 1).len(), 1);
    }
    assert_eq!(session.step(b"hello\r\n\r\n".to_vec(), 0), [""; 0]);
    let exit = session.end(false);
    // The request that waited is not answered any more.
    let more = session.from_server.recv_timeout(LIMIT);
    assert_eq!(more, Err(RecvTimeoutError::Disconnected), "{method}");
    (exit.code, exit.err)
}

/// Input that is no message decides how the server ends, also while a
/// request waits for the editor and gives up because of it: an
/// `initialized` at its first or second registration, or a change of
/// the settings. The thread that handles the request must not report an
/// end of its own, and which thread is first is a matter of luck, so
/// each runs many times.
#[test]
fn broken_input_decides_the_end_while_a_request_waits() {
    let waiting = [
        ("initialized", 0),
        ("initialized", 1),
        ("workspace/didChangeConfiguration", 0),
    ];
    for (method, answered) in waiting {
        for _ in 0..100 {
            let (code, err) = broken_while_waiting(method, answered);
            let want = (2, "gopls: invalid header line \"hello\"\n");
            assert_eq!((code, &*err), want, "{method}");
        }
    }
}
