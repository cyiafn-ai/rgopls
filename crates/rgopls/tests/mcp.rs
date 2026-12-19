//! The `rgopls` binary as an MCP server beside its editor's session
//! (`-mcp.listen`): what it answers each request over HTTP and what it
//! sends on the stream of events, compared with what gopls answered.
//!
//! `testdata/mcp.jsonl` holds gopls's answers, one scenario a line. To
//! record them again, name gopls in `RGOPLS_MCP_SERVER` and the file to
//! write in `RGOPLS_MCP_RECORD`:
//!
//! ```sh
//! RGOPLS_MCP_SERVER=$HOME/ref/bin/gopls \
//!     RGOPLS_MCP_RECORD=crates/rgopls/tests/testdata/mcp.jsonl \
//!     cargo test -p rgopls --test mcp
//! ```

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::io::{BufRead as _, BufReader, Read as _, Write as _};
    use std::net::TcpStream;
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::thread;
    use std::time::Duration;

    /// One request over HTTP: the method, the target (`ENDPOINT` is the
    /// path the stream names), the headers besides the length, and the
    /// body.
    type Step = (&'static str, &'static str, &'static str, &'static str);

    /// A scenario: its name, the settings of the editor's session, and
    /// its requests.
    type Scenario = (&'static str, &'static str, &'static [Step]);

    const JSON: &str = "Content-Type: application/json\r\n";

    /// A posted message.
    const fn post(body: &'static str) -> Step {
        ("POST", "ENDPOINT", JSON, body)
    }

    const DISCOVER: Step = post(
        r#"{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"test","version":"v1.0.0"}}}}"#,
    );
    const INITIALIZE: Step = post(
        r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2025-11-25","clientInfo":{"name":"test","version":"v1.0.0"},"capabilities":{"roots":{"listChanged":true}}}}"#,
    );
    const INITIALIZED: Step =
        post(r#"{"jsonrpc":"2.0","method":"notifications/initialized","params":{}}"#);

    const SCENARIOS: [Scenario; 5] = [
        (
            "methods",
            "{}",
            &[
                DISCOVER,
                INITIALIZE,
                INITIALIZED,
                post(r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#),
                post(r#"{"jsonrpc":"2.0","id":4,"method":"tools/list","params":{}}"#),
                post(r#"{"jsonrpc":"2.0","id":5,"method":"prompts/list"}"#),
                post(r#"{"jsonrpc":"2.0","id":6,"method":"resources/list","params":{}}"#),
                post(r#"{"jsonrpc":"2.0","id":7,"method":"resources/templates/list"}"#),
                post(
                    r#"{"jsonrpc":"2.0","id":8,"method":"logging/setLevel","params":{"level":"info"}}"#,
                ),
                post(r#"{"jsonrpc":"2.0","id":9,"method":"prompts/get","params":{"name":"x"}}"#),
                post(
                    r#"{"jsonrpc":"2.0","id":10,"method":"resources/read","params":{"uri":"file:///x"}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":11,"method":"completion/complete","params":{"ref":{"type":"ref/prompt","name":"x"},"argument":{"name":"a","value":"b"}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":12,"method":"resources/subscribe","params":{"uri":"file:///x"}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":13,"method":"resources/unsubscribe","params":{"uri":"file:///x"}}"#,
                ),
                post(r#"{"jsonrpc":"2.0","id":14,"method":"subscriptions/listen","params":{}}"#),
                post(
                    r#"{"jsonrpc":"2.0","id":15,"method":"initialize","params":{"protocolVersion":"1999-01-01","clientInfo":{"name":"t","version":"1"},"capabilities":{}}}"#,
                ),
                post(r#"{"jsonrpc":"2.0","id":16,"method":"server/discover","params":{}}"#),
                post(
                    r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}}"#,
                ),
                post(r#"{"jsonrpc":"2.0","id":17,"result":{}}"#),
            ],
        ),
        (
            "refusals",
            "{}",
            &[
                post(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#),
                post(r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#),
                post(r#"{"jsonrpc":"2.0","method":"ping"}"#),
                post(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call"}"#),
                post("nope"),
                post(r#"{"jsonrpc":"2.0","id":4,"method":"foo/bar","params":{}}"#),
                post(r#"{"jsonrpc":"2.0","id":5,"method":"notifications/initialized"}"#),
                ("POST", "ENDPOINT", "Content-Type: text/plain\r\n", "{}"),
                ("POST", "/", JSON, "{}"),
                ("POST", "/?sessionid=NOSUCHSESSION", JSON, "{}"),
                ("PUT", "ENDPOINT", JSON, "{}"),
                ("GET", "/", "Host: example.com\r\n", ""),
                (
                    "POST",
                    "ENDPOINT",
                    "Host: example.com\r\nContent-Type: application/json\r\n",
                    "{}",
                ),
                (
                    "POST",
                    "ENDPOINT",
                    "Content-Type: Application/JSON; charset=utf-8\r\n",
                    r#"{"jsonrpc":"2.0","id":6,"method":"ping"}"#,
                ),
            ],
        ),
        (
            "arguments",
            "{}",
            &[
                INITIALIZE,
                INITIALIZED,
                post(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"x"}}"#),
                post(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"arguments":{}}}"#),
                post(
                    r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"go_search","arguments":[1, "a"]}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"go_search","arguments":"x"}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"go_search","arguments":5.5}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"go_search","arguments":{"query":{"b":[1,2.5,null,"s",{"c":true}],"a":1e30,"d":0.00001}}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"go_search","arguments":{"query":null}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"go_search"}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"go_search","arguments":null}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"go_search","arguments":{"query":"m","b":1}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"go_diagnostics","arguments":{"files":[1]}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":14,"method":"tools/call","params":{"name":"go_diagnostics","arguments":{"files":"x"}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":15,"method":"tools/call","params":{"name":"go_search","arguments":{"query":""}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":16,"method":"tools/call","params":{"name":"go_search","arguments":{"query":"zzz"}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":17,"method":"tools/call","params":{"name":"go_workspace","arguments":{}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":18,"method":"tools/call","params":{"name":"go_rename_symbol","arguments":{"file":"/a.go","symbol":1}}}"#,
                ),
            ],
        ),
        (
            "switched",
            r#"{"mcpTools":{"go_context":true,"go_references":true,"go_search":false,"go_vulncheck":true}}"#,
            &[
                INITIALIZE,
                INITIALIZED,
                post(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#),
                post(
                    r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"go_search","arguments":{"query":"x"}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"go_references","arguments":{"location":{"uri":"file:///a.go","range":{"start":{"line":-1,"character":0},"end":{"line":0,"character":0}}}}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"go_references","arguments":{"location":{"uri":"file:///a.go","range":{"start":{"line":1.5,"character":0},"end":{"line":0,"character":0}}}}}}"#,
                ),
                post(
                    r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"go_references","arguments":{"location":{"uri":"file:///a.go","range":{"start":{"line":0,"character":5000000000},"end":{"line":0,"character":0}}}}}}"#,
                ),
            ],
        ),
        (
            "every tool",
            r#"{"mcpTools":{"go_context":true,"go_references":true,"go_file_metadata":true,"go_file_diagnostics":true}}"#,
            &[
                INITIALIZE,
                INITIALIZED,
                post(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list","params":{}}"#),
            ],
        ),
    ];

    /// What one scenario showed: the answer to each request, and the
    /// stream with its events.
    #[derive(Debug, PartialEq, Eq)]
    struct Shown {
        answers: Vec<String>,
        stream: String,
    }

    /// `text` without its `Date` header, and with the session id as
    /// `SESSIONID`.
    fn steady(text: &str, session: &str) -> String {
        let lines = text
            .split("\r\n")
            .filter(|line| !line.starts_with("Date: "));
        let text = lines.collect::<Vec<_>>().join("\r\n");
        if session.is_empty() {
            text
        } else {
            text.replace(session, "SESSIONID")
        }
    }

    /// Sends `body` to the editor's side of `server` behind its header.
    fn send(stdin: &mut ChildStdin, body: &str) {
        let framed = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        stdin.write_all(framed.as_bytes()).unwrap();
        stdin.flush().unwrap();
    }

    /// Starts `binary` as a server with MCP, initializes its editor's
    /// session with `options`, and returns it with the address of MCP.
    fn start(binary: &str, options: &str) -> (Child, String) {
        let mut server = Command::new(binary)
            .arg("-mcp.listen=localhost:0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut log = BufReader::new(server.stderr.take().unwrap());
        let mut line = String::new();
        let address = loop {
            line.clear();
            assert!(log.read_line(&mut line).unwrap() > 0, "no address logged");
            if let Some((_, address)) = line.split_once("listening on ") {
                break address.trim().to_owned();
            }
        };
        thread::spawn(move || std::io::copy(&mut log, &mut std::io::sink()));
        let mut stdin = server.stdin.take().unwrap();
        let initialize = format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"capabilities":{{}},"initializationOptions":{options}}}}}"#
        );
        send(&mut stdin, &initialize);
        send(
            &mut stdin,
            r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#,
        );
        let stdout = server.stdout.take().unwrap();
        thread::spawn(move || answer_calls(stdout, stdin));
        thread::sleep(Duration::from_millis(500));
        (server, address)
    }

    /// The length a header of the next message gives, or nothing when
    /// the server has ended.
    fn content_length(from: &mut impl std::io::BufRead) -> Option<usize> {
        let mut length = 0;
        loop {
            let mut line = String::new();
            if from.read_line(&mut line).ok()? == 0 {
                return None;
            }
            let line = line.trim();
            if line.is_empty() {
                return Some(length);
            }
            length = line
                .strip_prefix("Content-Length: ")
                .map_or(length, |value| value.parse().unwrap_or(0));
        }
    }

    /// Reads what the server sends its editor and answers each of its
    /// calls with `null`, until the server ends.
    fn answer_calls(stdout: impl std::io::Read, mut stdin: ChildStdin) {
        let mut from = BufReader::new(stdout);
        while let Some(length) = content_length(&mut from) {
            let mut body = vec![0; length];
            if from.read_exact(&mut body).is_err() {
                return;
            }
            let message = json::parse(&body).unwrap_or_default();
            if let (Some(id), Some(_)) = (message.get("id"), message.get("method")) {
                let id = json::to_string(id);
                send(
                    &mut stdin,
                    &format!(r#"{{"jsonrpc":"2.0","id":{id},"result":null}}"#),
                );
            }
        }
    }

    /// Everything that comes on `connection` until it ends or stays
    /// quiet for a while.
    fn drain(connection: &mut TcpStream) -> String {
        connection
            .set_read_timeout(Some(Duration::from_millis(800)))
            .unwrap();
        let mut got = Vec::new();
        let mut buffer = vec![0; 65_536];
        while let Ok(count) = connection.read(&mut buffer) {
            if count == 0 {
                break;
            }
            got.extend_from_slice(&buffer[..count]);
        }
        String::from_utf8_lossy(&got).into_owned()
    }

    /// Plays `scenario` to `binary`.
    fn play(binary: &str, (_, options, steps): &Scenario) -> Shown {
        let (mut server, address) = start(binary, options);
        let mut stream = TcpStream::connect(&address).unwrap();
        stream
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut head = Vec::new();
        let mut byte = [0];
        while !String::from_utf8_lossy(&head).contains("/?sessionid=")
            || !head.ends_with(b"\n\n\r\n")
        {
            stream.read_exact(&mut byte).unwrap();
            head.push(byte[0]);
        }
        let head = String::from_utf8_lossy(&head).into_owned();
        let endpoint = head
            .split("data: ")
            .nth(1)
            .and_then(|rest| rest.split('\n').next())
            .unwrap()
            .to_owned();
        let session = endpoint.trim_start_matches("/?sessionid=").to_owned();
        let mut answers = Vec::new();
        for (method, target, headers, body) in *steps {
            let target = target.replace("ENDPOINT", &endpoint);
            let host = if headers.contains("Host: ") {
                ""
            } else {
                "Host: localhost\r\n"
            };
            let request = format!(
                "{method} {target} HTTP/1.1\r\n{host}{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let mut connection = TcpStream::connect(&address).unwrap();
            connection.write_all(request.as_bytes()).unwrap();
            answers.push(steady(&drain(&mut connection), &session));
            thread::sleep(Duration::from_millis(150));
        }
        thread::sleep(Duration::from_millis(500));
        let rest = drain(&mut stream);
        server.kill().unwrap();
        server.wait().unwrap();
        Shown {
            answers,
            stream: steady(&format!("{head}{rest}"), &session),
        }
    }

    /// A scenario's line of the recorded file.
    fn line(name: &str, shown: &Shown) -> String {
        let mut out = "{\"name\":".to_owned();
        json::write_str(&mut out, name);
        out.push_str(",\"answers\":[");
        for (at, answer) in shown.answers.iter().enumerate() {
            if at > 0 {
                out.push(',');
            }
            json::write_str(&mut out, answer);
        }
        out.push_str("],\"stream\":");
        json::write_str(&mut out, &shown.stream);
        out.push('}');
        out
    }

    /// The scenarios of the recorded file, by name.
    fn recorded() -> Vec<(String, Shown)> {
        let text = include_str!("testdata/mcp.jsonl");
        let read = |line: &str| {
            let value = json::parse(line.as_bytes()).unwrap();
            let text = |value: &json::Value<'_>| value.as_str().unwrap().to_owned();
            let answers = value.get("answers").unwrap().as_array().unwrap();
            let shown = Shown {
                answers: answers.iter().map(text).collect(),
                stream: text(value.get("stream").unwrap()),
            };
            (text(value.get("name").unwrap()), shown)
        };
        text.lines().map(read).collect()
    }

    #[test]
    fn mcp_answers_as_gopls_does() {
        let binary = env::var("RGOPLS_MCP_SERVER")
            .unwrap_or_else(|_| env!("CARGO_BIN_EXE_rgopls").to_owned());
        if let Ok(path) = env::var("RGOPLS_MCP_RECORD") {
            let lines: Vec<String> = SCENARIOS
                .iter()
                .map(|scenario| line(scenario.0, &play(&binary, scenario)))
                .collect();
            let mut text = lines.join("\n");
            text.push('\n');
            fs::write(path, text).unwrap();
            return;
        }
        let recorded = recorded();
        assert_eq!(recorded.len(), SCENARIOS.len());
        for (scenario, (name, want)) in SCENARIOS.iter().zip(&recorded) {
            assert_eq!(scenario.0, name);
            let got = play(&binary, scenario);
            for (at, (got, want)) in got.answers.iter().zip(&want.answers).enumerate() {
                assert_eq!(got, want, "{name}: answer {at}");
            }
            let same = got
                .stream
                .bytes()
                .zip(want.stream.bytes())
                .take_while(|(a, b)| a == b);
            let from = same.count().saturating_sub(200);
            assert_eq!(
                got.stream.get(from..),
                want.stream.get(from..),
                "{name}: stream from byte {from}"
            );
        }
    }

    #[test]
    fn an_address_without_a_host_is_refused() {
        let output = Command::new(env!("CARGO_BIN_EXE_rgopls"))
            .arg("-mcp.listen=:0")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            "gopls: address :0 implicitly binds all network interfaces; please use an explicit host such as 0.0.0.0 (all interfaces) or localhost (safer)\n"
        );
    }
}
