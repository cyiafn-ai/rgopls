//! What gopls's directory filters say, compared with what the filters
//! here say of the same folders, rules and paths.

use super::{Filters, Folder};

/// The words of a part of a record, which have unit separators
/// between them.
fn words(part: &str) -> Vec<&str> {
    if part.is_empty() {
        Vec::new()
    } else {
        part.split('\x1f').collect()
    }
}

/// What the filters say of the case in `input`: the folder, the
/// module cache, the rules and the paths, with record separators
/// between. The answer has two letters for each path: `i` if the
/// rules alone keep it and `x` if not, then `o` if the view leaves
/// out the file at that path below the folder, or at that path if it
/// starts with a slash, and `k` if it keeps the file.
fn answer(input: &[u8]) -> String {
    let input = String::from_utf8_lossy(input);
    let mut parts = input.splitn(4, '\x1e');
    let mut part = || parts.next().unwrap_or_default();
    let (dir, gomodcache, rules) = (part(), part(), words(part()));
    // There is always a path, and it can be the empty one.
    let paths = part().split('\x1f');
    let filters = Filters::new(&rules);
    let folder = Folder::new(&gopath::clean(dir), gomodcache, &rules);
    let letters = paths.map(|path| {
        let file = if path.starts_with('/') {
            path.to_owned()
        } else {
            format!("{dir}/{path}")
        };
        let kept = if filters.includes(path) { "i" } else { "x" };
        let left = folder.leaves_out(&gopath::clean(&file));
        [kept, if left { "o" } else { "k" }].concat()
    });
    letters.collect()
}

#[test]
fn the_seed_filters_say_what_those_of_gopls_say() {
    let recorded = include_bytes!("seeds.tsv");
    assert_eq!(recorded::compare(recorded, answer), Ok(49));
}

/// The cases of a file that `record.sh filters` wrote, named by the
/// variable `RGOPLS_FILTERS`.
#[test]
fn filters_agree() {
    let compared = recorded::compare_file("RGOPLS_FILTERS", answer);
    if let Some(count) = compared.unwrap() {
        assert!(count > 1_000, "{count} records");
    }
}
