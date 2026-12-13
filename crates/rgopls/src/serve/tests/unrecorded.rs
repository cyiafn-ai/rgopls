//! What no recording holds of a session: requests that pile up behind
//! one that waits for the editor, the parameters gopls dies of, a
//! closed output, what follows `exit`, input that breaks while a
//! request waits, and an edit that no range of a text gives.

use std::fs;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use protocol::{Position, Range};

use super::sessions::{LIMIT, Session, done, framed, request};
use crate::serve::overlay::{Action, Modification, Splice};
use crate::serve::session as files;
use crate::typecheck::Texts;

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

/// A range of a text never gives an edit past its end. The files of a
/// session take one all the same, and keep their lines right.
#[test]
fn an_edit_past_the_end_of_a_text_ends_there() {
    let uri = "file:///a.txt";
    let at = |line, character| Position { line, character };
    let last_line = Range {
        start: at(3, 0),
        end: at(3, 1),
    };
    for (start, end, want) in [(5, 99, "one\nt+\n\nX"), (99, 7, "one\ntwo+\n\nX\n")] {
        let mut session = files::Session::default();
        let mut made = |action| session.modify(&mut [Modification { uri, action }]);
        // Opening a file makes gopls work out its views anew, and a
        // change to a file that is no Go does not.
        assert_eq!(
            made(Action::Open(1, b"one\ntwo\n".to_vec(), None)),
            Ok(true)
        );
        // A look for a range makes the files keep the lines of the text.
        assert!(matches!(session.splice(uri, last_line, ""), Some(Err(_))));
        let mut made = |action| session.modify(&mut [Modification { uri, action }]);
        assert_eq!(
            made(Action::Edit(2, Splice::at(start, end, "+\n\nx"))),
            Ok(false)
        );
        let Some(Ok(upper)) = session.splice(uri, last_line, "X") else {
            panic!("no fourth line after the edit at {start}");
        };
        let mut made = |action| session.modify(&mut [Modification { uri, action }]);
        assert_eq!(made(Action::Edit(3, upper)), Ok(false));
        assert_eq!(session.text(uri).as_deref(), Ok(want.as_bytes()), "{start}");
    }
}

/// A Go file is parsed once for each text of it. An open file has a
/// new text after every change. A file on disk has the text that was
/// read first until the server is told of a change, as in gopls,
/// which reads a file on disk once and waits for the editor to say
/// that it changed.
#[test]
fn a_file_is_parsed_once_for_each_text() {
    let dir = recorded::scratch("parsed").expect("the directory is made");
    let path = dir.join("a.go");
    let write = |text: &str| fs::write(&path, text).expect("the file is written");
    let uri = &*format!("file://{}", path.display());
    let mut session = files::Session::default();
    let parsed = |session: &files::Session| session.go_file(uri).expect("the file is read");
    let text =
        |session: &files::Session| String::from_utf8_lossy(parsed(session).src()).into_owned();

    write("package disk\n");
    let first = parsed(&session);
    assert!(Arc::ptr_eq(&first, &parsed(&session)));
    // The type check gets the same parse.
    let checked = Texts::parsed(&session, uri);
    assert!(checked.is_some_and(|checked| Arc::ptr_eq(&first, &checked)));
    write("package changed\n");
    assert!(Arc::ptr_eq(&first, &parsed(&session)));
    let made = |session: &mut files::Session, action| {
        session
            .modify(&mut [Modification { uri, action }])
            .expect("the change fits")
    };
    made(&mut session, Action::OnDisk);
    assert_eq!(text(&session), "package changed\n");

    made(
        &mut session,
        Action::Open(1, b"package open\n".to_vec(), None),
    );
    let open = parsed(&session);
    assert_eq!(open.src(), b"package open\n");
    assert!(Arc::ptr_eq(&open, &parsed(&session)));
    made(
        &mut session,
        Action::Change(2, b"package edited\n".to_vec()),
    );
    assert_eq!(text(&session), "package edited\n");
    // The text an open file had before is not kept beside the new one.
    assert_eq!(Arc::strong_count(&open), 1);

    made(&mut session, Action::Close);
    assert_eq!(text(&session), "package changed\n");
    fs::remove_file(&path).expect("the file is removed");
    assert_eq!(text(&session), "package changed\n");
    made(&mut session, Action::OnDisk);
    let gone = session.go_file(uri).map(|_| ());
    assert_eq!(
        gone,
        Err(format!(
            "stat {}: no such file or directory",
            path.display()
        ))
    );
    fs::remove_dir_all(&dir).expect("the directory is removed");
}
