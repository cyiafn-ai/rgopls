//! The seeds of the recorder in which an editor asks to rename, with
//! the answers of gopls: rgopls refuses by name what it does not
//! build yet, and gives gopls's answer everywhere else.

use std::borrow::Cow;
use std::sync::atomic::{AtomicUsize, Ordering};

use gosyntax::literal::unquote_bytes;

use super::sessions::answer;

/// The lines of an answer, each a frame or another line as the
/// recorder writes it.
fn lines(text: &[u8]) -> Vec<Vec<u8>> {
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
fn holds(text: &[u8], part: &[u8]) -> bool {
    text.windows(part.len()).any(|window| window == part)
}

/// What follows the last id of a frame.
fn id_of(frame: &[u8]) -> Option<&[u8]> {
    let key = b"\"id\":";
    let at = frame.windows(key.len()).rposition(|window| window == key)?;
    frame.get(at..)
}

/// `frame` with what gopls's conflict "would make it unexported"
/// names at random written `$USE` and `$PKG`: the use, which gopls
/// takes from a Go map (the recorder writes `$USE` there too), and the
/// package, which is the first with such a use in an order of the
/// packages that gopls takes from a Go map too.
fn steady(frame: &[u8]) -> Vec<u8> {
    let line = b"\\n".as_slice();
    let tail = b":\\tbreaking references from packages such as \\\"".as_slice();
    let mut out = Vec::with_capacity(frame.len());
    let mut rest = frame;
    while let Some(at) = rest.windows(tail.len()).position(|window| window == tail) {
        let before = rest.get(..at).unwrap_or_default();
        let start = before
            .windows(line.len())
            .rposition(|window| window == line);
        let Some(start) = start.map(|start| start + line.len()) else {
            break;
        };
        out.extend_from_slice(before.get(..start).unwrap_or_default());
        out.extend_from_slice(b"$USE");
        out.extend_from_slice(tail);
        rest = rest.get(at + tail.len()..).unwrap_or_default();
        let end = rest.windows(2).position(|window| window == b"\\\"");
        rest = rest.get(end.unwrap_or(0)..).unwrap_or_default();
        out.extend_from_slice(b"$PKG");
    }
    out.extend_from_slice(rest);
    out
}

/// Whether rgopls's answer `got` is gopls's `go`, but for frames in
/// which rgopls refuses by name what is not built yet in place of
/// gopls's answer to the same request, which `refused` counts, and
/// for the use and the package a conflict names at random.
fn same_or_refused(go: &[u8], got: &[u8], refused: &AtomicUsize) -> bool {
    if go == got {
        return true;
    }
    let (go, got) = (lines(go), lines(got));
    if go.len() != got.len() {
        return false;
    }
    let mut count = 0;
    for (go, got) in go.iter().zip(&got) {
        if steady(go) == steady(got) {
            continue;
        }
        let refusal = holds(got, b"\"message\":\"rgopls: ") && holds(got, b"not built yet\"");
        if !refusal || id_of(go).is_none() || id_of(go) != id_of(got) {
            return false;
        }
        count += 1;
    }
    refused.fetch_add(count, Ordering::Relaxed);
    true
}

/// The seeds in `recorded`, with how many sessions there are and how
/// many answers rgopls refuses.
fn compared(recorded: &[u8]) -> (Result<usize, String>, usize) {
    let refused = AtomicUsize::new(0);
    let same = |go: &[u8], got: &[u8]| same_or_refused(go, got, &refused);
    let sessions = recorded::compare_on_by(8, recorded, answer, same);
    (sessions, refused.into_inner())
}

/// Every seed that prepares a renaming: at every token of a file with
/// each kind of name and of the files of the folder `defs`, the
/// conflicts that a renaming can make, the package's test variant,
/// ranges over several nodes and files of other kinds.
#[cfg(unix)]
#[test]
fn the_seeds_that_prepare_and_check_renamings_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamed.tsv")), (Ok(14), 3));
}

/// Every token of that file renamed to `renamed`.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_to_a_new_name_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedto.tsv")), (Ok(6), 21));
}

/// Every token of that file renamed to `x`, which many names there
/// are already.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_to_a_name_in_use_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedx.tsv")), (Ok(6), 21));
}

/// Every token of the files of the folder `defs` renamed.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_in_the_folder_defs_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedd.tsv")), (Ok(8), 16));
}

/// Every token of the library of the folder `refs`, open with doc
/// links, renamed to a new exported name, with the tests of the
/// library listed and without.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_across_packages_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedg.tsv")), (Ok(4), 8));
}

/// Every token of the library renamed to `x`, which other packages
/// cannot name, and to `Limit`, which the library has.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_across_packages_into_conflicts_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedgx.tsv")), (Ok(4), 8));
}

/// Every token of the other files of the folder `refs` renamed.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_from_the_importers_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedgu.tsv")), (Ok(8), 12));
}
