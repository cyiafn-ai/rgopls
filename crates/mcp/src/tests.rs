//! Tests of the client against what the Go SDK's client did when it met
//! the same server, which `testdata/client.jsonl` holds, and of what the
//! client does on its own account. The crate's `CLAUDE.md` says how the
//! file is recorded.

use std::env;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use fake::{Config, Editor, Entry, Sandbox};
use gosyntax::literal::quote;
use json::Value;

use crate::{Client, Content, Script, Stub, watch};

/// The client as upstream's marker tests make it.
const CLIENT: Client<'static> = Client {
    name: "test",
    version: "v1.0.0",
    timeout: Duration::from_secs(5),
};

/// A message with the members of every object in order.
fn canonical(message: &[u8]) -> String {
    let mut value = json::parse(message).unwrap();
    value.sort_keys();
    json::to_string(&value)
}

/// The members of the list `key` of `record`.
fn list<'a>(record: &'a Value<'_>, key: &str) -> &'a [Value<'a>] {
    record
        .get(key)
        .and_then(Value::as_array)
        .unwrap_or_default()
}

/// The member `key` of `record` as a number, zero without one.
fn number(record: &Value<'_>, key: &str) -> u16 {
    let number = record.get(key).and_then(Value::as_i64).unwrap_or(0);
    u16::try_from(number).unwrap()
}

/// The member `key` of `record` as text, empty without one.
fn text<'a>(record: &'a Value<'_>, key: &str) -> &'a str {
    record.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// What the stub does in `scenario` besides sending events.
fn script(scenario: &Value<'_>) -> Script {
    let steps = list(scenario, "steps");
    Script {
        get: number(scenario, "get"),
        first: text(scenario, "first").to_owned(),
        silent: scenario.get("silent").is_some(),
        posts: steps.iter().map(|step| number(step, "status")).collect(),
    }
}

/// Plays the server of a scenario until the client has posted `count`
/// messages: each message gets the replies of its step. The result is
/// what the client posted.
fn serve(stub: &Stub, steps: &[Value<'_>], count: usize) -> Vec<String> {
    let mut sent = Vec::new();
    while sent.len() < count {
        let Some(message) = stub.posted(Duration::from_secs(5)) else {
            break;
        };
        let id = json::parse(&message).unwrap();
        let id = id.get("id").map_or_default(json::to_string);
        if let Some(step) = steps.get(sent.len()) {
            for reply in list(step, "reply") {
                let reply = reply.as_str().unwrap().replace("$ID", &id);
                stub.send(reply.as_bytes());
            }
            if step.get("close").is_some() {
                stub.hang_up();
            }
        }
        sent.push(canonical(&message));
    }
    sent
}

/// What a tool answered, as the Go recorder writes it down.
fn shown(contents: &[Content]) -> String {
    let parts = contents.iter().map(|content| match content {
        Content::Text(text) => format!("text {}", quote(text)),
        Content::Other(go_type) => (*go_type).to_owned(),
    });
    format!("content: {}", parts.collect::<Vec<_>>().join(", "))
}

/// Connects to the server at `address` and makes `calls`. The result
/// says how connecting ended, and then each call.
fn outcomes(address: &str, calls: &[Value<'_>]) -> Vec<String> {
    let mut session = match CLIENT.connect(address) {
        Ok(session) => session,
        Err(error) => return vec![format!("error: {error}")],
    };
    let mut outcomes = vec!["connected".to_owned()];
    for call in calls {
        let arguments = call.get("arguments").and_then(Value::as_str);
        let answered = session.call_tool(text(call, "tool"), arguments.unwrap_or("{}"));
        outcomes.push(match answered {
            Ok(contents) => shown(&contents),
            Err(error) => format!("error: {error}"),
        });
    }
    outcomes
}

/// What is compared of an outcome: all of it, but for the words of the
/// JSON decoder about a message that is no JSON, which the SDK takes
/// from a decoder of its own.
fn compared(outcome: &str) -> &str {
    let decoding = "unmarshaling jsonrpc message: ";
    let end = outcome.find(decoding).map(|at| at + decoding.len());
    end.and_then(|end| outcome.get(..end)).unwrap_or(outcome)
}

/// What is wrong with how the client did in `scenario`, compared with
/// the Go SDK's client.
fn compare(scenario: &Value<'_>) -> Option<String> {
    let stub = Stub::start(script(scenario)).unwrap();
    let want_sent: Vec<String> = list(scenario, "sent")
        .iter()
        .map(|message| canonical(message.as_str().unwrap().as_bytes()))
        .collect();
    let want: Vec<&str> = list(scenario, "outcomes")
        .iter()
        .map(|outcome| compared(outcome.as_str().unwrap()))
        .collect();
    let address = stub.address();
    let (mut sent, got) = thread::scope(|scope| {
        let client = scope.spawn(|| outcomes(address, list(scenario, "calls")));
        let sent = serve(&stub, list(scenario, "steps"), want_sent.len());
        (sent, client.join().unwrap())
    });
    // A message that the Go client did not post has arrived by now.
    sent.extend(stub.posted(Duration::ZERO).map(|extra| canonical(&extra)));
    let got: Vec<&str> = got.iter().map(|outcome| compared(outcome)).collect();
    let name = text(scenario, "name");
    if sent != want_sent {
        return Some(format!(
            "{name}: sent\n  {sent:?}\nGo's sent\n  {want_sent:?}"
        ));
    }
    (got != want).then(|| format!("{name}: ended\n  {got:?}\nGo's ended\n  {want:?}"))
}

#[test]
fn the_client_sends_and_reports_what_gos_does() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/testdata/client.jsonl");
    let recorded = std::fs::read_to_string(path).unwrap();
    let scenarios: Vec<Value<'_>> = recorded
        .lines()
        .map(|line| json::parse(line.as_bytes()).unwrap())
        .collect();
    assert_eq!(scenarios.len(), 28);
    // The first few that differ: each one may wait for a client that
    // never posts.
    let wrong: Vec<String> = scenarios.iter().filter_map(compare).take(3).collect();
    assert_eq!(wrong, [""; 0], "{}", wrong.join("\n"));
}

/// The steps of a server that greets as gopls does and then answers each
/// call with one of `replies`.
fn greeted(replies: &[&str]) -> Value<'static> {
    let step = |result: &str| {
        let reply = format!(r#"{{"jsonrpc":"2.0","id":$ID,"result":{result}}}"#);
        format!(r#"{{"reply":[{}]}}"#, json::to_string(&Value::from(reply)))
    };
    let mut steps = vec![
        step("{}"),
        step(r#"{"protocolVersion":"2025-06-18"}"#),
        "{}".to_owned(),
    ];
    steps.extend(replies.iter().map(|reply| step(reply)));
    let steps = format!("[{}]", steps.join(","));
    json::parse(steps.as_bytes()).unwrap().into_owned()
}

/// How the client ends on a server that plays `steps`, when it makes
/// `calls` calls of a tool with a limit of `timeout` for each step.
fn ends(steps: &Value<'_>, calls: usize, timeout: Duration) -> Vec<String> {
    let stub = Stub::start(Script::default()).unwrap();
    let address = stub.address();
    let steps = steps.as_array().unwrap();
    thread::scope(|scope| {
        let client = scope.spawn(|| {
            let client = Client { timeout, ..CLIENT };
            let mut session = match client.connect(address) {
                Ok(session) => session,
                Err(error) => return vec![format!("error: {error}")],
            };
            let call = |_| match session.call_tool("a", "{}") {
                Ok(contents) => shown(&contents),
                Err(error) => format!("error: {error}"),
            };
            (0..calls).map(call).collect()
        });
        serve(&stub, steps, steps.len());
        client.join().unwrap()
    })
}

#[test]
fn json_of_the_wrong_kind_is_refused_in_this_crates_words() {
    let wrong = [
        "5",
        r#"{"content":{}}"#,
        r#"{"content":[5]}"#,
        r#"{"content":[{"type":5}]}"#,
        r#"{"content":[{"type":"text","text":5}]}"#,
        r#"{"content":[{"type":"tool_result","content":5}]}"#,
        r#"{"content":[{"type":"tool_result","content":["a"]}]}"#,
    ];
    let refused = "error: calling \"tools/call\": the result is not JSON of the kind a tool \
                   answers with";
    let nested = "error: calling \"tools/call\": tool_result nested content: the result is not \
                  JSON of the kind a tool answers with";
    let mut want = vec![refused; wrong.len()];
    want.pop();
    want.push(nested);
    let got = ends(&greeted(&wrong), wrong.len(), Duration::from_secs(5));
    assert_eq!(got, want);
}

#[test]
fn a_server_that_speaks_the_newest_protocol_is_refused() {
    let offer =
        r#"{"jsonrpc":"2.0","id":$ID,"result":{"supportedVersions":["2025-11-25","2026-07-28"]}}"#;
    let steps = Value::from(vec![Value::from([(
        "reply",
        Value::from(vec![Value::from(offer)]),
    )])]);
    let got = ends(&steps, 0, Duration::from_secs(5));
    let want = "error: the server speaks the protocol of 2026-07-28, which this client does not";
    assert_eq!(got, [want]);
}

#[test]
fn a_server_that_does_not_answer_fails_the_call_in_time() {
    let started = Instant::now();
    let got = ends(&greeted(&[]), 1, Duration::from_millis(300));
    let late = "error: calling \"tools/call\": no answer within 0 seconds";
    assert_eq!(got, [late]);
    assert!(started.elapsed() < Duration::from_secs(5));
    let nowhere = CLIENT.connect("127.0.0.1:1").unwrap_err().to_string();
    assert!(nowhere.starts_with("connecting: "), "{nowhere}");
}

#[test]
fn a_call_is_polled_until_its_answer_comes() {
    let stub = Stub::start(Script::default()).unwrap();
    let address = stub.address();
    let steps = greeted(&[]);
    let mut session = thread::scope(|scope| {
        let connecting = scope.spawn(|| CLIENT.connect(address));
        serve(&stub, steps.as_array().unwrap(), 3);
        connecting.join().unwrap().unwrap()
    });
    let pending = session.begin_tool("slow", r#"{"a":1}"#).unwrap();
    let posted = stub.posted(Duration::from_secs(5)).unwrap();
    let want = r#"{"id":3,"jsonrpc":"2.0","method":"tools/call","params":{"arguments":{"a":1},"name":"slow"}}"#;
    assert_eq!(canonical(&posted), want);
    let soon = Duration::from_millis(1);
    assert_eq!(session.poll_tool(&pending, soon), Ok(None));
    stub.send(br#"{"jsonrpc":"2.0","method":"notifications/message","params":{}}"#);
    stub.send(br#"{"jsonrpc":"2.0","id":3,"result":{"content":[{"type":"text","text":"done"}]}}"#);
    let long = Duration::from_secs(5);
    assert_eq!(session.poll_tool(&pending, long), Ok(None));
    let done = session.poll_tool(&pending, long).unwrap().unwrap();
    assert_eq!(done, [Content::Text("done".to_owned())]);
}

#[test]
fn a_poll_ends_when_the_time_of_the_call_is_over() {
    let stub = Stub::start(Script::default()).unwrap();
    let address = stub.address();
    let steps = greeted(&[]);
    let client = Client {
        timeout: Duration::from_millis(300),
        ..CLIENT
    };
    let mut session = thread::scope(|scope| {
        let connecting = scope.spawn(|| client.connect(address));
        serve(&stub, steps.as_array().unwrap(), 3);
        connecting.join().unwrap().unwrap()
    });
    let started = Instant::now();
    let pending = session.begin_tool("slow", "{}").unwrap();
    let late = session.poll_tool(&pending, Duration::from_secs(60));
    let late = late.unwrap_err().to_string();
    assert_eq!(late, "calling \"tools/call\": no answer within 0 seconds");
    assert!(started.elapsed() < Duration::from_secs(5));
}

/// Runs the server that `RGOPLS_SERVER` names, gopls or rgopls once it
/// serves MCP, with the `go` it should use first in `PATH`: the client
/// finds its address, connects and calls a tool. Without the variable
/// there is nothing to run.
#[test]
fn a_real_server_answers_the_client() {
    let Ok(server) = env::var("RGOPLS_SERVER") else {
        return;
    };
    let files = [
        Entry {
            name: "go.mod",
            data: b"module example.com/real\n\ngo 1.23\n",
        },
        Entry {
            name: "a.go",
            data: b"package a\n",
        },
    ];
    let sandbox = Sandbox::new(&recorded::scratch("mcp").unwrap(), &files, &[]).unwrap();
    let config = Config {
        settings: &Value::Null,
        capabilities: None,
        env: &[],
        timeout: Duration::from_secs(60),
    };
    let mut command = Command::new(server);
    command
        .arg("-mcp.listen=localhost:0")
        .stderr(Stdio::piped());
    let mut editor = Editor::launch(&sandbox, &config, &mut command).unwrap();
    let loaded = "diagnosing initial workspace load";
    let waited = editor.wait_until(loaded, |state| state.completed(loaded) == 1);
    assert!(waited.is_ok(), "{waited:?}");
    let addresses = watch(editor.take_stderr().unwrap());
    let address = addresses.recv_timeout(Duration::from_secs(60)).unwrap();
    let client = Client {
        timeout: Duration::from_secs(60),
        ..CLIENT
    };
    let mut session = client.connect(&address).unwrap();
    let workspace = shown(&session.call_tool("go_workspace", "{}").unwrap());
    assert!(
        workspace.contains("go.mod (module example.com/real)"),
        "{workspace}"
    );
    let unknown = session.call_tool("no_such_tool", "{}").unwrap_err();
    assert_eq!(
        unknown.to_string(),
        "calling \"tools/call\": unknown tool \"no_such_tool\""
    );
    drop(session);
    editor.close().unwrap();
    sandbox.remove().unwrap();
}
