//! The `go.mod` and `go.work` files of the gopls marker tests.

use std::fs;
use std::path::Path;

use super::super::{File, WorkFile, format, parse};

/// Every such file either parses or is one of the few that a test keeps
/// broken on purpose, and a formatted file formats to itself.
#[test]
fn the_files_of_the_marker_tests_parse_and_print_stably() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../third_party/gopls/marker/testdata"
    );
    let (mut parsed, mut broken) = (0, Vec::new());
    for path in txtar::files_under(Path::new(root)).unwrap() {
        let data = fs::read(&path).unwrap();
        let archive = txtar::parse(&data);
        let wanted = archive.files.iter().filter(|file| {
            let name = file.name.rsplit('/').next().unwrap();
            name == "go.mod" || name == "go.work"
        });
        for member in wanted {
            let Ok(file) = parse(&member.name, &member.data) else {
                broken.push(format!("{}: {}", path.display(), member.name));
                continue;
            };
            let printed = format(&file);
            let again = format(&parse(&member.name, &printed).unwrap());
            assert!(printed == again, "{}: {}", path.display(), member.name);
            parsed += 1;
        }
    }
    assert!(broken.is_empty(), "files that do not parse: {broken:?}");
    assert_eq!(parsed, 325, "files");
}

/// What Go says of the last, in the order of the messages, of the four
/// files that are diffs, not files: a test's expected edit, under a name that starts with `@`.
const DIFF: &str = "@moveUpOneDir/go.mod:1: unknown directive: @@
@moveUpOneDir/go.mod:2: unknown directive: -replace
@moveUpOneDir/go.mod:3: unknown directive: +replace";

/// Go reads the directives of 321 of the files and refuses the other
/// four. The numbers and the message are those of x/mod v0.41.0.
#[test]
fn the_directives_of_the_marker_tests_are_read_as_go_reads_them() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../third_party/gopls/marker/testdata"
    );
    let (mut read, mut refused) = (0, Vec::new());
    for path in txtar::files_under(Path::new(root)).unwrap() {
        let data = fs::read(&path).unwrap();
        for member in &txtar::parse(&data).files {
            let errors = match member.name.rsplit('/').next().unwrap() {
                "go.mod" => File::parse(&member.name, &member.data).err(),
                "go.work" => WorkFile::parse(&member.name, &member.data).err(),
                _ => continue,
            };
            read += usize::from(errors.is_none());
            refused.extend(errors.map(|errors| errors.to_string()));
        }
    }
    refused.sort();
    assert_eq!((read, refused.len()), (321, 4));
    assert_eq!(refused.last().map(String::as_str), Some(DIFF));
}
