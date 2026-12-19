//! Whole sessions, and what gopls does in them, as
//! `../../../tools/gofixtures` records it: the steps an editor takes,
//! each with the number of messages that come back after it, and those
//! messages with the exit code and the standard error.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use gosyntax::literal::{quote, unquote};
use json::Value;
use recorded::Wire;

use super::super::{Setup, run};
use super::places::{PLACE, Places, furnished, stand_in};
use crate::cli::Exit;
use crate::gocommand::Surroundings;

/// How long the server gets to send a message or to end. It is far more
/// than it needs, so that a server that sends too little fails a test
/// instead of stopping it.
pub(super) const LIMIT: Duration = Duration::from_secs(5);

/// What stands in for a message that did not come.
pub(super) const SILENCE: &str = "nothing came";

/// A request that no server knows, which the editor here sends to learn
/// that the server has come to it.
const SYNC: &str = r#"{"jsonrpc":"2.0","id":"$sync","method":"$sync"}"#;

/// The calls of the server that the editor has not answered: their ids
/// as JSON text.
#[derive(Default)]
struct Owed(Vec<String>);

impl Owed {
    /// Takes note of the message `body`, which the server sent if
    /// `asks` and the editor if not.
    fn note(&mut self, body: &str, asks: bool) {
        let message = json::parse(body.as_bytes()).unwrap_or_default();
        let Some(id) = member(&message, "id").map(json::to_string) else {
            return;
        };
        if member(&message, "method").is_some() == asks {
            self.0.retain(|owed| *owed != id);
            if asks {
                self.0.push(id);
            }
        }
    }
}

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

/// What the log message of a load of packages has after the time.
const LOAD: &str = " go/packages.Load #";

/// What the log message of a `go` command that ended has.
const COMMAND: &str = " for GOROOT=";

/// What marks the log message of a new view.
const VIEW: &str = " Created View (#";

/// What stands before the number of a view in a log message.
const OF_VIEW: &str = "view_id=\\\"";

/// The number of the view that the log message `log` is about, if it
/// names one.
fn view_of(log: &str) -> Option<&str> {
    let (_, rest) = log.split_once(OF_VIEW)?;
    rest.split('\\').next()
}

/// The URI of the file that the message `body` tells the diagnostics
/// of.
fn file_of(body: &str) -> String {
    let message = json::parse(body.as_bytes()).unwrap_or_default();
    let uri = member(&message, "params").and_then(|params| member(params, "uri"));
    uri.and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// What the server sent after the step `sent`, in the order of the
/// recorder: the answer to the step if it is a cancellation, then the
/// other answers, then everything that neither tells of a file, ends
/// work nor logs, then the diagnostics and then the ends of work, each
/// in the order of their text, then the log messages.
fn ordered(sent: &str, got: Vec<String>) -> Vec<String> {
    let step = json::parse(sent.as_bytes()).unwrap_or_default();
    let cancels = member(&step, "method").and_then(Value::as_str) == Some("$/cancelRequest");
    let mut places = [const { Vec::new() }; 6];
    let [early, answers, first, told, over, logs] = &mut places;
    for body in got {
        let message = json::parse(body.as_bytes()).unwrap_or_default();
        let method = member(&message, "method").and_then(Value::as_str);
        let place = match method {
            Some("window/logMessage") => &mut *logs,
            None if cancels && message.get("id") == step.get("id") => &mut *early,
            None => &mut *answers,
            Some("textDocument/publishDiagnostics") => &mut *told,
            _ if ends(method, &body) => &mut *over,
            _ => &mut *first,
        };
        place.push(body);
    }
    // What the server tells of one file it tells in an order that
    // counts: the last is what the editor shows.
    told.sort_by_cached_key(|body| file_of(body));
    over.sort();
    // gopls loads and diagnoses each view on its own, and runs the
    // commands of a load side by side, so the recorder sorts the log
    // messages of a step with two loads, with messages about two
    // views or with a command of a load.
    let count = |mark| logs.iter().filter(|log| log.contains(mark)).count();
    let about: BTreeSet<&str> = logs.iter().filter_map(|log| view_of(log)).collect();
    if count(LOAD) > 1 || count(VIEW) > 1 || count(COMMAND) > 0 || about.len() > 1 {
        logs.sort();
    }
    places.concat().iter().map(|body| quote(body)).collect()
}

/// What stands before a token of work-done progress in a message.
const TOKEN: &str = "\"token\":\"";

/// `body` with the place of its token instead of the token, if it has
/// one that the server made up: `$1` for the first of `tokens`, which
/// are those of the session so far, and a new one joins them. An
/// error of the server names a token in quotes inside its text.
fn named(body: String, tokens: &mut Vec<String>) -> String {
    let token = body.split_once(TOKEN).and_then(|(before, rest)| {
        let (token, after) = rest.split_once('"')?;
        let made_up = !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_digit());
        made_up.then_some((before, token, after))
    });
    let mut body = match token {
        None => body,
        Some((before, token, after)) => {
            let known = tokens.iter().position(|known| known == token);
            let place = known.unwrap_or_else(|| {
                tokens.push(token.to_owned());
                tokens.len() - 1
            });
            format!("{before}{TOKEN}${}\"{after}", place + 1)
        }
    };
    for (place, token) in tokens.iter().enumerate() {
        let quoted = format!("\\\"{token}\\\"");
        if body.contains(&quoted) {
            body = body.replace(&quoted, &format!("\\\"${}\\\"", place + 1));
        }
    }
    body
}

/// What the directory is called that the server makes for the unsaved
/// texts it hands a `go` command, before the number it draws.
const OVERLAID: &str = "gocommand-";

/// `body` with `$N` in place of the number of each such directory,
/// which the log of a command names with the setting `verboseOutput`.
fn unnumbered(body: String) -> String {
    if !body.contains(OVERLAID) {
        return body;
    }
    let mut parts = body.split(OVERLAID);
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.extend([OVERLAID, "$N"]);
        out.push_str(part.trim_start_matches(|digit: char| digit.is_ascii_digit()));
    }
    out
}

/// The message `body` with `$TIME` for the result id of semantic
/// tokens, which is the time of the answer, as the recorder writes it.
fn untimed(body: String) -> String {
    const ID: &str = "\"resultId\":\"";
    let Some((before, rest)) = body.split_once(ID) else {
        return body;
    };
    let after = rest.split_once('"').map_or("", |(_, after)| after);
    format!("{before}{ID}$TIME\"{after}")
}

/// The step `body` with the token the server made up where the step
/// names one by its place among `tokens`, as the recorder sent it.
fn unnamed(body: String, tokens: &[String]) -> String {
    let named = body.split_once(TOKEN).and_then(|(before, rest)| {
        let (place, after) = rest.strip_prefix('$')?.split_once('"')?;
        let token = tokens.get(place.parse::<usize>().ok()?.checked_sub(1)?)?;
        Some(format!("{before}{TOKEN}{token}\"{after}"))
    });
    named.unwrap_or(body)
}

/// The next `count` messages of the server, without their headers.
pub(super) fn take(from: &Receiver<Vec<u8>>, count: usize) -> Vec<String> {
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
    pub(super) to_server: Option<Sender<Vec<u8>>>,
    pub(super) from_server: Receiver<Vec<u8>>,
    /// How the server ended, once it has.
    verdict: Receiver<Exit>,
}

impl Session {
    /// Starts a server that finds no `go` command, as none of the
    /// recorder does.
    pub(super) fn start() -> Self {
        Self::start_in(None)
    }

    /// Starts a server that looks for the `go` command in `path`, the
    /// value of `PATH`.
    pub(super) fn start_in(path: Option<OsString>) -> Self {
        let host = Surroundings::new(path.map(|path| ("PATH".into(), path)));
        Self::start_with(host)
    }

    /// Starts a server in the surroundings `host`.
    fn start_with(host: Surroundings) -> Self {
        let (to_server, sent) = mpsc::channel();
        // The server writes a message behind its header with one call,
        // so every buffer from this writer is one message.
        let (output, from_server) = Wire::new();
        let (done, verdict) = mpsc::channel();
        let setup = Setup {
            executable: "$GOPLS".into(),
            now: || UNIX_EPOCH + NOW,
            host,
        };
        let held = Vec::new();
        thread::spawn(move || done.send(run(Input { sent, held }, output, setup, None)));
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

    /// Waits until the server has done all that it was told, and
    /// returns what it sent meanwhile: it takes a request in turn, so
    /// its answer to one that it does not know comes after everything
    /// else. The recorder waits for gopls in the same way.
    fn settle(&self) -> Vec<String> {
        let sent = self.to_server.as_ref().map(|to| to.send(framed(SYNC)));
        let mut got = Vec::new();
        while sent == Some(Ok(())) {
            match take(&self.from_server, 1).pop() {
                Some(body) if body.contains(r#""id":"$sync""#) => break,
                Some(body) if body != SILENCE => got.push("more came".into()),
                _ => {
                    got.push(SILENCE.into());
                    break;
                }
            }
        }
        got
    }

    /// How the server ends, with its input closed first if `closes`.
    /// A server that waits for nothing is waited for before that.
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

/// `body` with the folders in order that it lists as without a view,
/// if it is the message that does. gopls lists them in the order of a
/// Go map, so the recorder sorts the lines of the JSON text, and the
/// order of the server here is tested in `views.rs`.
fn sorted_folders(body: &str) -> String {
    if !body.contains(r#""message":"Error loading workspace folders ("#) {
        return body.to_owned();
    }
    let mut lines: Vec<&str> = body.split(r"\n").collect();
    if let [_, folders @ .., _] = lines.as_mut_slice() {
        folders.sort_unstable();
    }
    lines.join(r"\n")
}

/// `body` with what the editor is to watch in order, if it is a
/// registration for that: gopls lists the patterns in the order of a
/// Go map, so the recorder sorts them in the JSON text, and the order
/// of the server here is tested in `views.rs`.
fn sorted_watchers(body: &str) -> String {
    const OPENS: &str = "\"watchers\":[{";
    let Some((before, rest)) = body.split_once(OPENS) else {
        return body.to_owned();
    };
    let Some((list, after)) = rest.split_once("}]") else {
        return body.to_owned();
    };
    let mut items: Vec<&str> = list.split("},{").collect();
    items.sort_unstable();
    format!("{before}{OPENS}{}}}]{after}", items.join("},{"))
}

/// What opens the first line of a session with a `go` command, before
/// the script that is the command.
const TOOL: &str = "go 0 ";

/// What the `go` command of a session wrote down, as the recorder
/// keeps it: gopls starts two commands at a time when it loads
/// packages, so the lines of a session with a load are sorted.
fn noted(went: &str) -> String {
    if !went.contains("{{context.GOARCH}}") {
        return went.to_owned();
    }
    let mut lines: Vec<&str> = went.split_inclusive('\n').collect();
    lines.sort_unstable();
    lines.concat()
}

/// Plays the session in `input` to a server and returns what it did, in
/// the form the recorder writes for gopls. A session that starts with
/// a `go` command gets it as the only program of its `PATH`, and what
/// the command wrote down is the last line of the answer.
pub(super) fn answer(input: &[u8]) -> String {
    let input = str::from_utf8(input).unwrap();
    let tool = input
        .strip_prefix(TOOL)
        .and_then(|rest| rest.split_once('\n'));
    let Some((script, steps)) = tool else {
        if !input.contains(PLACE) {
            return play(input, &Places::nowhere(), Surroundings::default());
        }
        let (home, places) = furnished();
        let played = play(input, &places, Surroundings::default());
        fs::remove_dir_all(home).unwrap();
        return played;
    };
    let (home, places) = furnished();
    let bin = stand_in(&home, &unquote(script).unwrap());
    // gopls runs in the directory of the session, and so do the
    // commands it starts for a folder that has no path.
    // Go tells a program it starts in a directory where it is, with
    // `PWD`, so the gopls of the recorder has that variable.
    let ws = home.join("ws");
    let variables = [
        ("PATH", bin.into_os_string()),
        ("PWD", ws.clone().into_os_string()),
    ];
    let host = Surroundings::new(variables.map(|(name, value)| (name.into(), value)));
    let played = play(steps, &places, host.within(ws));
    let went = fs::read_to_string(home.join("golog")).unwrap_or_default();
    fs::remove_dir_all(home).unwrap();
    format!("{played}\ngo {}", quote(&noted(&places.named(&went))))
}

/// Plays the session in `input` to a server in the surroundings
/// `host`, with the directories `places`, and returns what the server
/// did.
fn play(input: &str, places: &Places, host: Surroundings) -> String {
    let mut session = Session::start_with(host);
    let (mut lines, mut tokens) = (Vec::new(), Vec::new());
    let (mut closes, mut owed) = (false, Owed::default());
    let mut waits = true;
    for line in input.lines() {
        let mut words = line.splitn(3, ' ');
        let (kind, count, body) = (words.next(), words.next(), words.next());
        let (Some(count), Some(body)) = (count, body) else {
            closes = kind == Some("close");
            break;
        };
        let body = unquote(body).unwrap().replace(PLACE, &places.dir);
        let body = unnamed(body, &tokens);
        let bytes = if kind == Some("raw") {
            // What follows may be the rest of a message to the server.
            waits = false;
            body.as_bytes().to_vec()
        } else {
            framed(&body)
        };
        let count: usize = count.parse().unwrap();
        owed.note(&body, false);
        let got = session.step(bytes, count);
        for body in &got {
            owed.note(body, true);
        }
        // A server that said too little once is not waited for again.
        let silent = got.len() < count || got.last().is_some_and(|last| last == SILENCE);
        let got = got.into_iter().map(|body| places.named(&body));
        let got = got.map(|body| sorted_watchers(&sorted_folders(&body)));
        let got = got.map(|body| untimed(unnumbered(named(body, &mut tokens))));
        lines.push(ordered(&body, got.collect()).join(" "));
        if silent {
            waits = false;
            break;
        }
    }
    // A server that waits for an answer takes no request.
    if closes && waits && owed.0.is_empty() {
        lines.extend(session.settle());
    }
    let exit = session.end(closes);
    let more = session.from_server.try_iter().map(|_| "more came".into());
    lines.extend(more.collect::<Vec<String>>());
    lines.push(format!("exit {}\nerr {}", exit.code, quote(&exit.err)));
    lines.join("\n")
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
