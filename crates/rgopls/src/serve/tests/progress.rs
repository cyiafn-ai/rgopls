//! What the recorder cannot record of the work a server tells its
//! editor about: the tokens themselves, what gopls dies of, and what
//! goes on while a token is waited for.

use std::sync::mpsc::RecvTimeoutError;

use super::sessions::{LIMIT, Session, done, framed, request};

/// The `initialize` of an editor that shows progress and whose user
/// wants to hear of all work.
const LOUD: &str = concat!(
    r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"#,
    r#""initializationOptions":{"verboseWorkDoneProgress":true},"#,
    r#""capabilities":{"window":{"workDoneProgress":true}}}}"#,
);

/// A session with such an editor up to where the server has asked for
/// the token of the look at the telemetry prompt, its call 2, with
/// what the server sent after `initialized`.
fn loud() -> (Session, Vec<String>) {
    let session = Session::start();
    assert_eq!(session.step(framed(LOUD), 1).len(), 1);
    let mut sent = session.step(framed(&request(None, "initialized")), 1);
    sent.extend(session.step(done(1), 3));
    // A server that says too little fails here, at the first wait.
    let asked = sent.last().is_some_and(|last| last.contains("\"id\":2}"));
    assert!(asked, "{sent:?}");
    (session, sent)
}

/// The token that the message `body` names.
fn token(body: &str) -> &str {
    let (_, rest) = body.split_once(r#""token":""#).unwrap();
    rest.split_once('"').unwrap().0
}

/// Every piece of work gets a token of its own: a number below 2^63,
/// as gopls draws them, which no editor has seen before.
#[test]
fn every_work_has_a_token_of_its_own() {
    let (mut session, mut sent) = loud();
    sent.extend(session.step(done(2), 2));
    let change = request(Some(5), "workspace/didChangeConfiguration");
    sent.extend(session.step(framed(&change), 1));
    sent.extend(session.step(done(3), 3));
    let asked = |body: &&String| body.contains("window/workDoneProgress/create");
    let mut made: Vec<&str> = sent.iter().filter(asked).map(|body| token(body)).collect();
    assert_eq!(made.len(), 3, "{sent:?}");
    for token in &made {
        assert!(
            token.parse::<i64>().is_ok_and(|drawn| drawn >= 0),
            "{token}"
        );
    }
    // What is said of a piece of work is said under its token.
    for (body, work) in [(1, 0), (2, 0), (4, 1), (5, 1), (7, 2), (8, 2)] {
        let said = sent.get(body).map(|body| token(body));
        assert_eq!(said, made.get(work).copied(), "{sent:?}");
    }
    made.sort_unstable();
    made.dedup();
    assert_eq!(made.len(), 3, "{sent:?}");
    assert_eq!(session.end(true).code, 0);
}

/// gopls looks at the telemetry prompt beside its requests, so the
/// next request does not wait for the editor to make the token for
/// that work. The recorder sends none then, because the order of what
/// gopls answers is open.
#[test]
fn requests_are_answered_while_the_prompt_waits_for_its_token() {
    let (mut session, _) = loud();
    let answers = session.step(framed(&request(Some(7), "x")), 1);
    let want = r#"{"jsonrpc":"2.0","error":{"code":-32601,"message":"JSON RPC method not found: \"x\""},"id":7}"#;
    assert_eq!(answers, [want]);
    let told = session.step(done(2), 2);
    assert!(told.concat().contains(r#""kind":"end""#), "{told:?}");
    assert_eq!(session.end(true).code, 0);
}

/// gopls dies of a token that is a list or an object, which Go cannot
/// look up in a map. The server here does not know such a token
/// either, and says so.
#[test]
fn a_token_that_kills_gopls_is_one_nobody_knows() {
    let mut session = Session::start();
    let tokens = [
        ("[1]", "[%!q(float64=1)]"),
        (r#"{"a":"b"}"#, r#"map[\"a\":\"b\"]"#),
    ];
    for (token, shown) in tokens {
        let body = format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"window/workDoneProgress/cancel","params":{{"token":{token}}}}}"#
        );
        let want = format!(
            r#"{{"jsonrpc":"2.0","error":{{"code":0,"message":"token {shown} not found in progress"}},"id":1}}"#
        );
        assert_eq!(session.step(framed(&body), 1), [want]);
    }
    assert_eq!(session.end(true).code, 0);
}

/// Input that is no message ends the server also while a request waits
/// for the token of its work, and the request is not answered any more,
/// although it has nothing else to ask the editor.
#[test]
fn broken_input_decides_the_end_while_work_waits_for_its_token() {
    for _ in 0..50 {
        let (mut session, _) = loud();
        assert_eq!(session.step(done(2), 2).len(), 2);
        let change = request(Some(9), "workspace/didChangeConfiguration");
        let asked = session.step(framed(&change), 1);
        assert!(asked.concat().contains("\"id\":3}"), "{asked:?}");
        assert_eq!(session.step(b"hello\r\n\r\n".to_vec(), 0), [""; 0]);
        let exit = session.end(false);
        let want = (2, "gopls: invalid header line \"hello\"\n");
        assert_eq!((exit.code, &*exit.err), want);
        let more = session.from_server.recv_timeout(LIMIT);
        assert_eq!(more, Err(RecvTimeoutError::Disconnected));
    }
}
