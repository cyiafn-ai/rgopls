//! The `rgopls` binary as a server on its standard streams: how a
//! session starts and ends, and the exit codes, which only the process
//! itself can show.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{self, Write as _};
    use std::process::{Command, Output, Stdio};

    /// `body` behind its header.
    fn framed(body: &str) -> String {
        format!("Content-Length: {}\r\n\r\n{body}", body.len())
    }

    /// A message with the method `method`, as a call if it has an `id`.
    fn request(id: Option<i64>, method: &str) -> String {
        let id = id.map_or_else(String::new, |id| format!("\"id\":{id},"));
        framed(&format!(
            "{{\"jsonrpc\":\"2.0\",{id}\"method\":\"{method}\"}}"
        ))
    }

    /// Runs the binary with `args` and writes `input` to it. With
    /// `closes`, its input ends there; otherwise it stays open until
    /// the server has ended by itself.
    fn served(args: &[&str], input: &str, closes: bool) -> io::Result<Output> {
        let mut server = Command::new(env!("CARGO_BIN_EXE_rgopls"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = server.stdin.take();
        if let Some(stdin) = &mut stdin {
            stdin.write_all(input.as_bytes())?;
        }
        if closes {
            drop(stdin.take());
        }
        // A session here sends less than a pipe holds, so the server
        // never waits for a reader.
        server.wait()?;
        server.wait_with_output()
    }

    /// The messages in `output`, without their headers.
    fn messages(output: &[u8]) -> Vec<String> {
        let text = String::from_utf8_lossy(output);
        let bodies = text.split("Content-Length: ").skip(1);
        let body = |part: &str| part.split_once("\r\n\r\n").map(|(_, body)| body.to_owned());
        bodies.filter_map(body).collect()
    }

    #[test]
    fn a_session_runs_from_initialize_to_exit() {
        let input = [
            request(Some(1), "initialize"),
            request(None, "initialized"),
            request(Some(2), "shutdown"),
            request(None, "exit"),
        ]
        .concat();
        for args in [
            &[][..],
            &["serve"],
            &["-mode=stdio", "-rpc.trace=false", "serve"],
        ] {
            let output = served(args, &input, false).unwrap();
            assert_eq!(output.status.code(), Some(0), "{args:?}");
            assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{args:?}");
            let sent = messages(&output.stdout);
            let [result, log, done] = sent.as_slice() else {
                panic!("{args:?}: {sent:?}");
            };
            let start = r#"{"jsonrpc":"2.0","result":{"capabilities":{"textDocumentSync":"#;
            assert!(result.starts_with(start), "{result}");
            let name = r#""serverInfo":{"name":"gopls","version":"{\"GoVersion\":\"go1.27.0\","#;
            assert!(result.contains(name), "{result}");
            assert!(
                result.ends_with(r#"\"Version\":\"v0.24.0\"}"}},"id":1}"#),
                "{result}"
            );
            assert!(
                log.ends_with(r#" Shutdown session\n\tshutdown_session=1\n"}}"#),
                "{log}"
            );
            assert_eq!(done, r#"{"jsonrpc":"2.0","result":null,"id":2}"#);
        }
    }

    #[test]
    fn exit_without_shutdown_fails() {
        let input = [request(Some(1), "initialize"), request(None, "exit")].concat();
        let output = served(&[], &input, false).unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(messages(&output.stdout).len(), 1);
        assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    }

    #[test]
    fn the_end_of_the_input_ends_the_server() {
        for input in [String::new(), request(Some(1), "initialize")] {
            let output = served(&["serve"], &input, true).unwrap();
            assert_eq!(output.status.code(), Some(0));
            assert_eq!(String::from_utf8_lossy(&output.stderr), "");
        }
    }

    #[test]
    fn input_that_is_no_message_ends_the_server_with_the_reason() {
        let input = format!("{}hello\r\n\r\n", request(Some(1), "x"));
        let output = served(&[], &input, true).unwrap();
        assert_eq!(output.status.code(), Some(2));
        let said = "gopls: invalid header line \"hello\"\n";
        assert_eq!(String::from_utf8_lossy(&output.stderr), said);
    }

    #[test]
    fn a_handshake_names_the_binary() {
        let input = [request(Some(1), "gopls/sessions"), request(None, "exit")].concat();
        let output = served(&[], &input, false).unwrap();
        let path = fs::canonicalize(env!("CARGO_BIN_EXE_rgopls")).unwrap();
        let named = format!("\"goplsPath\":\"{}\"", path.display());
        let sent = messages(&output.stdout).concat();
        assert!(sent.contains(&named), "{sent}");
    }

    #[test]
    fn the_server_does_not_start_for_what_it_cannot_do() {
        let output = served(&["serve", "x", "y"], "", true).unwrap();
        assert_eq!(output.status.code(), Some(2));
        let said = concat!(
            "gopls: server does not take arguments, got [x y]\n",
            "run a server for Go code using the Language Server Protocol\n\n",
            "Usage:\n  gopls [flags] serve [server-flags]\n",
        );
        assert_eq!(String::from_utf8_lossy(&output.stderr), said);
        for (args, flag) in [
            (&["-rpc.trace"][..], "rpc.trace"),
            (&["serve", "-listen=localhost:0"], "listen"),
            (&["-mode=x", "-logfile", "auto", "serve"], "logfile"),
            (&["-vv"], "vv"),
        ] {
            let output = served(args, "", true).unwrap();
            assert_eq!(output.status.code(), Some(1), "{args:?}");
            let said = format!("rgopls: the flag -{flag} is not built yet\n");
            assert_eq!(String::from_utf8_lossy(&output.stderr), said, "{args:?}");
            assert_eq!(String::from_utf8_lossy(&output.stdout), "", "{args:?}");
        }
    }
}
