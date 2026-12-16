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

/// `frame` with the conflicts of an interface method in named
/// interfaces that have both names in order: gopls finds those
/// interfaces in a Go map, and rgopls in the order of the source.
fn interfaces_sorted(frame: &[u8]) -> Vec<u8> {
    let key = b"\"message\":\"".as_slice();
    let Some(at) = frame.windows(key.len()).position(|window| window == key) else {
        return frame.to_vec();
    };
    let (head, message) = frame.split_at(at + key.len());
    let mut groups: Vec<Vec<&[u8]>> = Vec::new();
    for piece in split(message, b"\\n") {
        match groups.last_mut() {
            Some(group) if !holds(piece, b": renaming this interface method") => group.push(piece),
            _ => groups.push(vec![piece]),
        }
    }
    let named = |group: &Vec<&[u8]>| {
        group
            .iter()
            .any(|piece| holds(piece, b"\\tin named interface type"))
    };
    let mut sorted: Vec<Vec<&[u8]>> = groups
        .iter()
        .filter(|group| named(group))
        .cloned()
        .collect();
    sorted.sort();
    let mut sorted = sorted.into_iter();
    let mut out = head.to_vec();
    for (index, group) in groups.iter().enumerate() {
        let group = if named(group) {
            sorted.next().unwrap_or_default()
        } else {
            group.clone()
        };
        if index > 0 {
            out.extend_from_slice(b"\\n");
        }
        out.extend_from_slice(&group.join(b"\\n".as_slice()));
    }
    out
}

/// The parts of `text` between the separators `separator`.
fn split<'a>(text: &'a [u8], separator: &'a [u8]) -> Vec<&'a [u8]> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(at) = rest
        .windows(separator.len())
        .position(|window| window == separator)
    {
        parts.push(rest.get(..at).unwrap_or_default());
        rest = rest.get(at + separator.len()..).unwrap_or_default();
    }
    parts.push(rest);
    parts
}

/// Whether rgopls's answer `got` is gopls's `go`, but for frames in
/// which rgopls refuses by name what is not built yet in place of
/// gopls's answer to the same request, which `counts` counts, for
/// conflicts of interface constraints, and
/// for the use and the package a conflict names at random and the
/// order of the named interfaces of a conflict.
fn same_or_refused(go: &[u8], got: &[u8], counts: &Counts) -> bool {
    if go == got {
        return true;
    }
    let (go, got) = (lines(go), lines(got));
    if go.len() != got.len() {
        return false;
    }
    let (mut refused, mut loose) = (0, 0);
    for (go, got) in go.iter().zip(&got) {
        if steady(go) == steady(got) || interfaces_sorted(go) == interfaces_sorted(got) {
            continue;
        }
        if id_of(go).is_none() || id_of(go) != id_of(got) {
            return false;
        }
        if holds(got, b"\"message\":\"rgopls: ") && holds(got, b"not built yet\"") {
            refused += 1;
        } else if by_constraint(go) && by_constraint(got) {
            loose += 1;
        } else {
            return false;
        }
    }
    counts.refused.fetch_add(refused, Ordering::Relaxed);
    counts.loose.fetch_add(loose, Ordering::Relaxed);
    true
}

/// Whether `frame` is a conflict that an interface constraint makes:
/// gopls keeps the constraints of a package in a Go map, so which of
/// them it names, and how many conflicts it finds before it stops,
/// changes run to run.
fn by_constraint(frame: &[u8]) -> bool {
    holds(frame, b"\"error\":")
        && (holds(frame, b"no longer assignable to interface")
            || holds(frame, b"invoked via interface"))
}

/// How many answers rgopls refuses, and how many conflicts of
/// interface constraints are taken for gopls's without a comparison
/// of their words.
#[derive(Default)]
struct Counts {
    refused: AtomicUsize,
    loose: AtomicUsize,
}

/// How many sessions there are in seeds, how many answers rgopls
/// refuses and how many conflicts are not compared word for word.
type Compared = (Result<usize, String>, usize, usize);

/// The seeds in `recorded`, with how many sessions there are, how
/// many answers rgopls refuses and how many conflicts of interface
/// constraints are not compared word for word.
fn compared(recorded: &[u8]) -> Compared {
    let counts = Counts::default();
    let same = |go: &[u8], got: &[u8]| same_or_refused(go, got, &counts);
    let sessions = recorded::compare_on_by(8, recorded, answer, same);
    (
        sessions,
        counts.refused.into_inner(),
        counts.loose.into_inner(),
    )
}

/// Every seed that prepares a renaming: at every token of a file with
/// each kind of name and of the files of the folder `defs`, the
/// conflicts that a renaming can make, the package's test variant,
/// ranges over several nodes and files of other kinds.
#[cfg(unix)]
#[test]
fn the_seeds_that_prepare_and_check_renamings_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamed.tsv")), (Ok(14), 2, 0));
}

/// Every token of that file renamed to `renamed`.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_to_a_new_name_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedto.tsv")), (Ok(6), 11, 0));
}

/// Every token of that file renamed to `x`, which many names there
/// are already.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_to_a_name_in_use_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedx.tsv")), (Ok(6), 11, 0));
}

/// Every token of the files of the folder `defs` renamed.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_in_the_folder_defs_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedd.tsv")), (Ok(8), 6, 0));
}

/// Every token of the library of the folder `refs`, open with doc
/// links, renamed to a new exported name, with the tests of the
/// library listed and without.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_across_packages_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedg.tsv")), (Ok(4), 6, 0));
}

/// Every token of the library renamed to `x`, which other packages
/// cannot name, and to `Limit`, which the library has.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_across_packages_into_conflicts_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedgx.tsv")), (Ok(4), 6, 0));
}

/// Every token of the other files of the folder `refs` renamed.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_from_the_importers_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedgu.tsv")), (Ok(8), 6, 0));
}

/// Every token of a file of methods, interfaces and the constraints
/// between them renamed to a new name.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_methods_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedm.tsv")), (Ok(8), 15, 4));
}

/// Every token of that file renamed to `Size`, a method that some of
/// its types have.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_methods_into_conflicts_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedmx.tsv")), (Ok(8), 15, 1));
}

/// Every token of that file renamed to `Close`, a method of an
/// interface that others embed.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_methods_to_an_interface_method_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedmc.tsv")), (Ok(8), 15, 3));
}

/// Methods renamed in a package with a type error and in one with a
/// syntax error, where gopls checks no interface.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_methods_in_broken_packages_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedmb.tsv")), (Ok(8), 0, 0));
}

/// The method of each interface and type of a file in which each
/// way of needing a type to satisfy an interface is the only use of
/// the two: every conflict is the one gopls finds.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_methods_in_each_constraint_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedms.tsv")), (Ok(1), 0, 0));
}

/// A method of the library that the package top calls through the
/// package between, renamed with and without an interface of the
/// package between that the library's type must satisfy.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_methods_across_packages_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedma.tsv")), (Ok(4), 0, 0));
}

/// Packages of the folder `moves` renamed at their package clauses,
/// with and without a test listing and with and without moving the
/// packages below: by name and by path, to names taken and free, with
/// test files, importers, replace lines and directories that are not
/// empty.
#[cfg(unix)]
#[test]
fn the_seeds_that_rename_packages_get_the_answers_of_gopls() {
    assert_eq!(compared(include_bytes!("renamedp.tsv")), (Ok(4), 0, 0));
}
