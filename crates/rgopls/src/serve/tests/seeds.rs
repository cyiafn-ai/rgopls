//! The seeds of the recorder: sessions that are committed with the
//! answers of gopls, one file a subject, so that the gate compares
//! without gopls. `record.sh seeds` writes the files.

use super::sessions::answer;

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

/// And every seed about the files an editor opens, changes, saves
/// and closes, and those that change on disk, in a world without a
/// `go` command.
#[test]
fn the_seeds_with_documents_get_the_answers_of_gopls() {
    let recorded = include_bytes!("documents.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(48));
}

/// And every seed about the folders an editor names.
#[test]
fn the_seeds_with_folders_get_the_answers_of_gopls() {
    let recorded = include_bytes!("folders.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(33));
}

/// And every seed with a `go` command that does not tell the Go
/// environment of a folder: it is asked what gopls asks, where and
/// with the variables gopls gives it, and no further once an answer
/// is none.
#[cfg(unix)]
#[test]
fn the_seeds_with_a_go_command_get_the_answers_of_gopls() {
    let recorded = include_bytes!("goenv.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(30));
}

/// And every seed with a `go` command that tells the Go environment
/// of a folder: the server makes a view of the folder, asks the
/// command for its packages as gopls does, and says what gopls says
/// when the command lists none.
#[cfg(unix)]
#[test]
fn the_seeds_with_loads_get_the_answers_of_gopls() {
    let recorded = include_bytes!("loads.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(58));
}

/// So does every seed with more of what views do: old releases of Go,
/// workspace files, folders taken for added and registrations.
#[cfg(unix)]
#[test]
fn the_seeds_with_views_get_the_answers_of_gopls() {
    let recorded = include_bytes!("kept.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(26));
}

/// And every seed in which files are opened, changed, saved and closed
/// in folders with views whose packages do not load.
#[cfg(unix)]
#[test]
fn the_seeds_with_files_in_views_get_the_answers_of_gopls() {
    let recorded = include_bytes!("files.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(35));
}

/// And every seed about what the `go` command is asked for an open
/// file and when it is asked for everything anew: programs of one
/// file, the files a load depends on, a diagnosis that is given up.
#[cfg(unix)]
#[test]
fn the_seeds_with_files_asked_about_get_the_answers_of_gopls() {
    let recorded = include_bytes!("asked.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(20));
}

/// And every seed about folders with views that the editor takes
/// away, and about views that are made while files are open.
#[cfg(unix)]
#[test]
fn the_seeds_with_folders_taken_away_get_the_answers_of_gopls() {
    let recorded = include_bytes!("taken.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(14));
}

/// And every seed about settings that change while folders have
/// views.
#[cfg(unix)]
#[test]
fn the_seeds_with_settings_changed_under_views_get_the_answers_of_gopls() {
    let recorded = include_bytes!("retuned.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(16));
}

/// And every seed with a `go` command that lists packages, none of
/// them one a view works on: the view keeps a graph of them, and an
/// open file without a package is told why.
#[cfg(unix)]
#[test]
fn the_seeds_with_listed_packages_get_the_answers_of_gopls() {
    let recorded = include_bytes!("landed.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(30));
}

/// And every seed in which a change makes packages of a view stale:
/// the view drops them and asks the `go` command for them again by
/// their paths.
#[cfg(unix)]
#[test]
fn the_seeds_with_stale_packages_get_the_answers_of_gopls() {
    let recorded = include_bytes!("reloaded.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(25));
}

/// And every seed in which an editor asks for the folding ranges of
/// files: with and without a view, of open files and files on disk,
/// and of files that are no Go files or cannot be read.
#[cfg(unix)]
#[test]
fn the_seeds_with_folding_ranges_get_the_answers_of_gopls() {
    let recorded = include_bytes!("folded.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(20));
}

/// And every seed in which an editor asks for selection ranges: in
/// every state of the session, of files on disk and open, of files of
/// other kinds, at places that are not in the file, and so deep that
/// gopls cannot write the answer.
#[cfg(unix)]
#[test]
fn the_seeds_with_selection_ranges_get_the_answers_of_gopls() {
    let recorded = include_bytes!("selected.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(9));
}

/// And every seed in which an editor asks for document symbols: in
/// every state of the session, of files on disk and open, of files of
/// other kinds or that cannot be read, of files with syntax errors, as
/// a tree and as a flat list.
#[cfg(unix)]
#[test]
fn the_seeds_with_document_symbols_get_the_answers_of_gopls() {
    let recorded = include_bytes!("symbolled.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(9));
}

/// And every seed in which an editor asks for the edits that format a
/// file: Go files clean, messy, broken and with bytes that are not
/// UTF-8, `go.mod` and `go.work` files, files of other kinds or that
/// cannot be read, and gofumpt.
#[cfg(unix)]
#[test]
fn the_seeds_with_formatting_get_the_answers_of_gopls() {
    let recorded = include_bytes!("formatted.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(9));
}

/// gopls formats a Go file without errors with gofumpt when the setting
/// `gofumpt` is on, which is not ported. The last seed with formatting
/// has the setting and a broken file, which gofmt formats; made clean,
/// the file is refused.
#[cfg(unix)]
#[test]
fn formatting_with_gofumpt_is_refused() {
    let recorded = include_bytes!("formatted.tsv");
    let last = recorded
        .split(|&byte| byte == b'\n')
        .rfind(|line| !line.is_empty())
        .unwrap();
    let quoted = last.split(|&byte| byte == b'\t').next().unwrap();
    let input = gosyntax::literal::unquote_bytes(quoted).unwrap();
    let input = String::from_utf8(input.into_owned()).unwrap();
    assert!(input.contains("gofumpt"), "{input}");
    let clean = input.replacen("if x", "x()", 1);
    assert_ne!(clean, input);
    let answered = answer(clean.as_bytes());
    assert!(
        answered.contains("rgopls: formatting with gofumpt is not built yet"),
        "{answered}"
    );
}

/// And every seed in which gopls checks the types of packages: what
/// the type checker says of them is published as gopls publishes it.
#[cfg(unix)]
#[test]
fn the_seeds_with_types_get_the_answers_of_gopls() {
    let recorded = include_bytes!("typed.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(23));
}
