//! Go's golden files: `TestPrintGolden`, `TestPrintParse` and
//! `TestWorkPrintParse`.

use std::fs;
use std::path::{Path, PathBuf};

use super::super::{File, FileSyntax, Line, ParseErrors, Run, Stmt, WorkFile, format, parse};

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

/// The files with directives that Go cannot read, as `TestPrintParse`
/// lists them. For these the golden file is the tree printed as it is.
const NO_RULES: [&str; 5] = [
    "testdata/block.golden",
    "testdata/block.in",
    "testdata/comment.golden",
    "testdata/comment.in",
    "testdata/rule1.golden",
];

/// The tree of the file at `path` after its directives are read, as a
/// `go.work` file when it is under `work/`.
fn read(path: &Path, data: &[u8]) -> Result<FileSyntax, ParseErrors> {
    let name = path.to_string_lossy();
    if path.parent().is_some_and(|folder| folder.ends_with("work")) {
        WorkFile::parse(&name, data).map(|file| file.syntax)
    } else {
        File::parse(&name, data).map(|file| file.syntax)
    }
}

#[test]
fn directives_are_read_from_the_files_go_reads_them_from() {
    for path in files("in").into_iter().chain(files("golden")) {
        let data = fs::read(&path).unwrap();
        let unreadable = NO_RULES.iter().any(|name| path.ends_with(name));
        let read = read(&path, &data);
        assert_eq!(read.is_err(), unreadable, "{}: {read:?}", path.display());
        let Ok(tree) = read else { continue };
        // Reading the printed file gives the same tree again.
        let printed = format(&tree);
        let again = self::read(&path, &printed).unwrap();
        assert_eq!(shape(&tree), shape(&again), "{}", path.display());
        assert!(format(&again) == printed, "{}", path.display());
    }
}

#[test]
fn an_input_file_is_printed_as_its_golden_file() {
    let inputs = files("in");
    assert_eq!(inputs.len(), 15, "input files");
    for path in inputs {
        let data = fs::read(&path).unwrap();
        let golden = fs::read(path.with_extension("golden")).unwrap();
        let tree = read(&path, &data).or_else(|_| parse("go.mod", &data));
        let printed = format(&tree.unwrap());
        assert!(printed == golden, "{}", path.display());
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
