//! The seeds of the recorder in which open files make gopls want
//! views of their own, with the answers of gopls.

use super::sessions::answer;

/// And every seed in which open files make gopls want views of their
/// own: files for other systems, a module inside the folder's, and
/// settings that change while such a view is there.
#[cfg(unix)]
#[test]
fn the_seeds_with_views_for_open_files_get_the_answers_of_gopls() {
    let recorded = include_bytes!("regrouped.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(6));
}
