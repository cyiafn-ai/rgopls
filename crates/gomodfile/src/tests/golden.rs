//! Go's golden files: `TestPrintGolden` and the syntax half of
//! `TestPrintParse`.

use std::fs;
use std::path::{Path, PathBuf};

use super::super::{FileSyntax, Line, Run, Stmt, format, parse};

/// The files of Go's `modfile/testdata`, `work/` included, with the
/// given extension.
fn files(extension: &str) -> Vec<PathBuf> {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../third_party/xmod/modfile/testdata"
    );
    let mut files = txtar::files_under(Path::new(root)).unwrap();
    files.retain(|path| path.extension().is_some_and(|found| found == extension));
    files.sort();
    files
}

/// The tree without positions and comments, as Go's `eqchecker` sees it:
/// the kind of each node and its tokens.
fn shape(file: &FileSyntax) -> Vec<String> {
    let words = |run: Run| {
        let tokens = file.tokens(run).iter();
        let texts = tokens.map(|&token| file.text(token).escape_ascii().to_string());
        texts.collect::<Vec<_>>()
    };
    let line = |line: &Line| format!("line {} {:?}", line.in_block, words(line.tokens));
    let mut out = Vec::new();
    for stmt in file.stmts() {
        match stmt {
            Stmt::Comments(_) => out.push("comments".to_owned()),
            Stmt::Line(one) => out.push(line(one)),
            Stmt::Block(block) => {
                out.push(format!("block {:?}", words(block.tokens)));
                out.extend(block.lines.iter().map(line));
            }
        }
    }
    out
}

#[test]
fn a_golden_file_is_printed_as_it_is() {
    let golden = files("golden");
    assert_eq!(golden.len(), 17, "golden files");
    for path in golden {
        let data = fs::read(&path).unwrap();
        let file = parse("go.mod", &data).unwrap();
        assert!(format(&file) == data, "{}", path.display());
    }
}

/// The inputs with directives that Go cannot read. Their golden files
/// are the tree printed as it is. Every other golden file was printed
/// after Go read the directives, which takes the quotes off a string
/// that does not need them, so there the comparison leaves quotes out.
const TREE_ONLY: [&str; 2] = ["testdata/block.in", "testdata/comment.in"];

#[test]
fn an_input_file_is_printed_as_its_golden_file() {
    let inputs = files("in");
    assert_eq!(inputs.len(), 15, "input files");
    for path in inputs {
        let data = fs::read(&path).unwrap();
        let mut golden = String::from_utf8(fs::read(path.with_extension("golden")).unwrap());
        let file = parse("go.mod", &data).unwrap();
        let mut printed = String::from_utf8(format(&file));
        if !TREE_ONLY.iter().any(|name| path.ends_with(name)) {
            golden = golden.map(|text| text.replace('"', ""));
            printed = printed.map(|text| text.replace('"', ""));
        }
        assert_eq!(printed, golden, "{}", path.display());
    }
}

#[test]
fn printing_keeps_the_tree() {
    for path in files("in").into_iter().chain(files("golden")) {
        let data = fs::read(&path).unwrap();
        let file = parse("go.mod", &data).unwrap();
        let again = parse("go.mod", &format(&file)).unwrap();
        assert_eq!(shape(&file), shape(&again), "{}", path.display());
    }
}
