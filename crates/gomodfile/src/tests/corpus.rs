//! The `go.mod` and `go.work` files of the gopls marker tests.

use std::fs;
use std::path::Path;

use super::super::{format, parse};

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
