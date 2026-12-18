//! What the tests of requests that rgopls answers only in part share:
//! the frames of a recorded answer, and whether a frame is rgopls's
//! refusal of what is not built yet.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Mutex;

use gosyntax::literal::unquote_bytes;

use super::sessions::answer;

/// The lines of an answer, each a frame or another line as the
/// recorder writes it.
pub(super) fn lines(text: &[u8]) -> Vec<Vec<u8>> {
    let lines = text.split(|&byte| byte == b'\n').map(|line| {
        if line.first() == Some(&b'"') {
            unquote_bytes(line).map_or_else(|_| line.to_vec(), Cow::into_owned)
        } else {
            line.to_vec()
        }
    });
    lines.collect()
}

/// Whether `text` holds `part`.
pub(super) fn holds(text: &[u8], part: &[u8]) -> bool {
    text.windows(part.len()).any(|window| window == part)
}

/// What follows the last id of a frame.
pub(super) fn id_of(frame: &[u8]) -> Option<&[u8]> {
    let last = |key: &[u8]| frame.windows(key.len()).rposition(|window| window == key);
    let at = last(b"\"id\":").or_else(|| last(b"\\\"id\\\":"))?;
    frame.get(at..)
}

/// Where the words of rgopls's refusal start in `frame`, a frame or,
/// escaped, a frame among others of one step.
fn refusal_start(frame: &[u8]) -> Option<usize> {
    [
        &b"\"message\":\"rgopls: "[..],
        &b"\\\"message\\\":\\\"rgopls: "[..],
    ]
    .into_iter()
    .find_map(|key| {
        let at = frame.windows(key.len()).position(|window| window == key)?;
        Some(at + key.len())
    })
}

/// Whether `frame` is rgopls's refusal of what is not built yet.
pub(super) fn is_refusal(frame: &[u8]) -> bool {
    refusal_start(frame).is_some() && holds(frame, b"not built yet")
}

/// The words of rgopls's refusal in `frame`, from after `rgopls: ` up
/// to the end of the message.
fn refusal_words(frame: &[u8]) -> String {
    let rest = refusal_start(frame)
        .and_then(|at| frame.get(at..))
        .unwrap_or_default();
    let end = rest
        .iter()
        .position(|&byte| byte == b'"' || byte == b'\\')
        .unwrap_or(rest.len());
    String::from_utf8_lossy(rest.get(..end).unwrap_or_default()).into_owned()
}

/// The words of rgopls's refusals in `got`, if it is gopls's answer
/// `go` but for frames in which rgopls refuses by name what is not
/// built yet in place of gopls's answer to the same request.
pub(super) fn refusals(go: &[u8], got: &[u8]) -> Option<Vec<String>> {
    if go == got {
        return Some(Vec::new());
    }
    let (go, got) = (lines(go), lines(got));
    if go.len() != got.len() {
        return None;
    }
    let mut words = Vec::new();
    for (go, got) in go.iter().zip(&got) {
        if go == got {
            continue;
        }
        if id_of(go).is_none() || id_of(go) != id_of(got) || !is_refusal(got) {
            return None;
        }
        words.push(refusal_words(got));
    }
    Some(words)
}

/// How many times each refusal was given.
pub(super) type Refused = BTreeMap<String, usize>;

/// How many sessions `recorded` has, if rgopls answers each as gopls
/// does or refuses by name, and the words of the refusals.
pub(super) fn compared(recorded: &[u8]) -> (Result<usize, String>, Refused) {
    let refused = Mutex::new(Refused::new());
    let same = |go: &[u8], got: &[u8]| {
        let Some(words) = refusals(go, got) else {
            return false;
        };
        if let Ok(mut refused) = refused.lock() {
            for one in words {
                *refused.entry(one).or_default() += 1;
            }
        }
        true
    };
    let sessions = recorded::compare_on_by(8, recorded, answer, same);
    (sessions, refused.into_inner().unwrap_or_default())
}
