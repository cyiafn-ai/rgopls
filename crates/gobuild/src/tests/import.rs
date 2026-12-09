//! Comparisons of `Package::import` with what Go made of the same
//! directories, recorded by `tools/importfixtures`.

use std::fmt::Write as _;
use std::{fs, io};

use gosyntax::literal::{quote, quote_bytes};
use recorded::{compare, compare_file};

use super::super::{
    DebugLine, Declared, DirImports, Fault, Flavour, List, Package, Part, Raw, ScanFault, Scanned,
};
use super::context;

/// Go's answers for the seeds of the recorder.
const IMPORT_SEEDS: &[u8] = include_bytes!("testdata/import.tsv");

/// The lists of declarations under the names Go gives them.
const DECLARED: [&str; 6] = [
    "Imports",
    "TestImports",
    "XTestImports",
    "EmbedPatterns",
    "TestEmbedPatterns",
    "XTestEmbedPatterns",
];

/// What the lists of [`DECLARED`] hold, in the same order.
const KEYS: [(Declared, Part); 6] = [
    (Declared::Import, Part::Package),
    (Declared::Import, Part::Test),
    (Declared::Import, Part::XTest),
    (Declared::Embed, Part::Package),
    (Declared::Embed, Part::Test),
    (Declared::Embed, Part::XTest),
];

/// Takes the first line off `rest`.
fn line<'a>(rest: &mut &'a [u8]) -> &'a str {
    let end = rest.iter().position(|&byte| byte == b'\n').unwrap();
    let (line, after) = rest.split_at(end);
    *rest = &after[1..];
    str::from_utf8(line).unwrap()
}

/// The files of an import record after its first two lines: for each a
/// name, a length and that many bytes. A length of -1 stands for a file
/// that cannot be opened.
fn files(mut rest: &[u8], dir: &str) -> Vec<Scanned> {
    let mut scanned = Vec::new();
    while !rest.is_empty() {
        let name = line(&mut rest);
        let length = line(&mut rest);
        // The data is taken off even for a file that is not read.
        let Ok(length) = length.parse::<usize>() else {
            let text = format!("open {dir}/{name}: no such file or directory");
            scanned.extend(Scanned::irregular(name, text.into()));
            continue;
        };
        let (data, after) = rest.split_at(length);
        rest = after;
        scanned.extend(Scanned::scan_with_comments(name, || Ok(data)));
    }
    // A directory is read in the order of its names.
    scanned.sort_by(|a, b| a.name.cmp(&b.name));
    scanned
}

/// The source files of the directory `dir` on disk. Like Go, it passes
/// over directories and links to them.
fn files_on_disk(dir: &str) -> Vec<Scanned> {
    let mut scanned = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        // Go words the reason in lower case and without the number.
        let text = |error: io::Error| -> Box<str> {
            let reason = error.to_string().to_lowercase();
            let reason = reason.split(" (os error").next().unwrap();
            format!("open {dir}/{name}: {reason}").into()
        };
        scanned.extend(match fs::metadata(&path) {
            Ok(_) => Scanned::scan_with_comments(name, || fs::read(&path).map_err(text)),
            Err(error) => Scanned::irregular(name, text(error)),
        });
    }
    scanned
}

/// What a directory imports as the recorder's `recScan` writes it down.
fn dump_scan(scan: Result<DirImports<'_>, ScanFault>) -> String {
    let list = |paths: &[&[u8]]| {
        let quoted: Vec<String> = paths.iter().map(|path| quote_bytes(path)).collect();
        quoted.join(" ")
    };
    match scan {
        Ok(found) => format!(
            "Scan=[{}] Test=[{}]\n",
            list(&found.imports),
            list(&found.test_imports)
        ),
        Err(fault) => format!("ScanError={fault}\n"),
    }
}

/// A package as the recorder's `recDump` writes one down.
fn dump(package: &Package) -> String {
    let mut text = format!(
        "Name={} BinaryOnly={}\n",
        quote(&package.name),
        package.binary_only
    );
    if let Some(comment) = &package.import_comment {
        writeln!(text, "ImportComment={}", quote_bytes(comment)).unwrap();
    }
    for list in List::ALL {
        let names: Vec<String> = package.listed(list).map(quote).collect();
        if !names.is_empty() {
            writeln!(text, "{}=[{}]", list.name(), names.join(" ")).unwrap();
        }
    }
    for (name, (declared, part)) in DECLARED.into_iter().zip(KEYS) {
        let mut declarations = package.declared(declared, part).peekable();
        if declarations.peek().is_none() {
            continue;
        }
        write!(text, "{name}=").unwrap();
        for declaration in declarations {
            let first = package.position(declaration);
            write!(text, " {}@{first}", quote(&declaration.text)).unwrap();
        }
        text.push('\n');
    }
    match &package.fault {
        None => {}
        Some(fault @ Fault::NoGo(_)) => writeln!(text, "NoGoError={fault}").unwrap(),
        Some(fault @ Fault::Syntax(errors)) => {
            writeln!(text, "ErrorList={fault}").unwrap();
            for error in errors {
                writeln!(text, "\t{error}").unwrap();
            }
        }
        Some(fault @ (Fault::MultiplePackages(_) | Fault::Other(_))) => {
            writeln!(text, "Error={fault}").unwrap();
        }
    }
    text
}

/// What this crate makes of the directory of an import record.
fn import_answer(input: &[u8]) -> String {
    let mut rest = input;
    let (flavour, context_line) = line(&mut rest).split_once(' ').unwrap();
    let dir = line(&mut rest);
    let scanned = if rest == b"@disk" {
        files_on_disk(dir)
    } else {
        files(rest, dir)
    };
    let context = context(context_line);
    let flavour = match flavour {
        "build" => Flavour::Build,
        "index" => Flavour::Index,
        "comments" => return dump(&Package::import_outside_modules(&context, dir, &scanned)),
        other => panic!("{other} is no flavour"),
    };
    let package = Package::import(&context, flavour, dir, &scanned);
    let scan = DirImports::scan(&context, flavour, dir, &scanned);
    format!("{}{}", dump(&package), dump_scan(scan))
}

#[test]
fn packages_agree_with_go_on_the_seeds() {
    assert_eq!(compare(IMPORT_SEEDS, import_answer), Ok(2680));
}

#[test]
fn packages_agree_with_go_on_a_recorded_tree() {
    let compared = compare_file("GOBUILD_TREE", import_answer);
    assert!(matches!(compared, Ok(None | Some(1000..))), "{compared:?}");
}

#[test]
fn packages_agree_with_go_on_recorded_fixtures() {
    let compared = compare_file("GOBUILD_IMPORT", import_answer);
    assert!(
        matches!(compared, Ok(None | Some(100_000..))),
        "{compared:?}"
    );
}

#[test]
fn a_file_that_cannot_be_opened_stops_the_reader_and_counts_for_the_index() {
    // The recorder runs as root, which opens every file, so this one is
    // from reading Go: `imports.ScanDir` returns the error of the open,
    // and `importRaw` keeps the file, without imports.
    let denied = "open /d/a.go: permission denied";
    let scanned = [
        Scanned::scan("a.go", || Err::<&[u8], _>(denied.into())).unwrap(),
        Scanned::scan("b.go", || Ok(b"package p\nimport \"b\"\n")).unwrap(),
    ];
    let context = context("linux amd64 1 27 - -");
    assert_eq!(
        DirImports::scan(&context, Flavour::Build, "/d", &scanned),
        Err(ScanFault::Unread(denied.into()))
    );
    let indexed = DirImports {
        imports: vec![&b"b"[..]],
        test_imports: Vec::new(),
    };
    assert_eq!(
        DirImports::scan(&context, Flavour::Index, "/d", &scanned),
        Ok(indexed)
    );
}

#[test]
fn an_import_comment_is_read_only_when_asked() {
    // Finding it is a second pass over the comments above the package
    // clause, which a listing with modules has no use for.
    let source = b"// Doc.\n\npackage p // import \"x/y\"\n";
    let comment = |scanned: Scanned| scanned.top.unwrap().go.unwrap().import_comment;
    let plain = Scanned::scan("a.go", || Ok(source)).unwrap();
    assert_eq!(comment(plain), None);
    let asked = Scanned::scan_with_comments("a.go", || Ok(source)).unwrap();
    assert_eq!(comment(asked).as_deref(), Some(&b"\"x/y\""[..]));
}

#[test]
fn the_go_debug_lines_above_the_package_clause_are_kept() {
    // From reading Go: `readGoInfo` keeps the `//go:` comments above
    // the package clause with their positions, and the builder checks
    // those that start with `//go:debug`. `crates/golist` compares the
    // outcome with `go list`.
    let context = context("linux amd64 1 27 - -");
    let lines = |name: &str, source: &str| -> Vec<String> {
        let scanned = [Scanned::scan(name, || Ok(source.as_bytes())).unwrap()];
        let package = Package::import(&context, Flavour::Build, "/d", &scanned);
        let shown = |line: &DebugLine| {
            let part = match line.part {
                Part::Package => "package",
                Part::Test => "test",
                Part::XTest => "xtest",
            };
            format!("{part} {} {}", line.position, line.text)
        };
        package.debug_lines.iter().map(shown).collect()
    };
    assert_eq!(
        lines("a.go", "//go:debug panicnil=1\r\npackage p\n"),
        ["package /d/a.go:1:1 //go:debug panicnil=1"]
    );
    assert_eq!(
        lines(
            "a.go",
            "// Doc.\n\n  //go:debugx\n//go:debug a=b\n\npackage p\n"
        ),
        [
            "package /d/a.go:3:3 //go:debugx",
            "package /d/a.go:4:1 //go:debug a=b"
        ]
    );
    // Go takes the carriage returns out of a comment before it looks.
    assert_eq!(
        lines("a.go", "//\rgo:debug a=b\n//\rgood\n// go\npackage p\n"),
        ["package /d/a.go:1:1 //go:debug a=b"]
    );
    // A `//line` directive moves what follows it, and names a file
    // relative to the directory.
    assert_eq!(
        lines("a.go", "//line x/../y.go:7\n//go:debug a=b\npackage p\n"),
        ["package /d/y.go:7 //go:debug a=b"]
    );
    let none: [&str; 0] = [];
    assert_eq!(lines("a.go", "package p\n//go:debug panicnil=1\n"), none);
    assert_eq!(
        lines("a.go", "/*\n//go:debug panicnil=1\n*/\npackage p\n"),
        none
    );
    assert_eq!(lines("a.go", "// go:debug panicnil=1\npackage p\n"), none);
    assert_eq!(lines("a.go", "//go:embed x\npackage p\n"), none);
    let line = "//go:debug panicnil=1\npackage p";
    assert_eq!(
        lines("a_test.go", &format!("{line}\n")),
        ["test /d/a_test.go:1:1 //go:debug panicnil=1"]
    );
    assert_eq!(
        lines("a_test.go", &format!("{line}_test\n")),
        ["xtest /d/a_test.go:1:1 //go:debug panicnil=1"]
    );
    // A file that is not for the build has no lines to check.
    assert_eq!(
        lines(
            "a.go",
            "//go:build ignore\n\n//go:debug panicnil=1\npackage p\n"
        ),
        none
    );
}

#[test]
fn named_files_count_whatever_their_build_and_keep_their_order() {
    // Go's `UseAllFiles`, which the `go` command sets for Go files
    // named on its command line. `crates/golist` compares the outcome
    // with `go list`.
    let context = context("linux amd64 1 27 - -");
    let scan = |name: &str, source: &str| Scanned::scan(name, || Ok(source.as_bytes())).unwrap();
    let files = [
        scan("b_windows.go", "//go:build ignore\n\npackage b\n"),
        scan("a.go", "package a\n"),
        scan("c.go", "//go:build (\n\npackage b\n"),
    ];
    let named: Vec<&Scanned> = files.iter().collect();
    let package = Package::import_named(&context, "/d", &named);
    assert_eq!(&*package.name, "b", "the first file names the package");
    let listed: Vec<&str> = package.listed(List::Go).collect();
    assert_eq!(listed, ["b_windows.go", "a.go"]);
    let clash = "found packages b (b_windows.go) and a (a.go) in /d";
    assert_eq!(
        package.fault.map(|fault| fault.to_string()),
        Some(clash.into())
    );
    // A wrong line is an error even so, and the first error stays.
    let wrong: Vec<&Scanned> = files.iter().rev().collect();
    let package = Package::import_named(&context, "/d", &wrong);
    let text = "c.go: parsing //go:build line: missing close paren";
    assert_eq!(
        package.fault.map(|fault| fault.to_string()),
        Some(text.into())
    );
    // A directory takes neither file.
    let package = Package::import(&context, Flavour::Build, "/d", &files);
    assert_eq!(package.listed(List::Go).collect::<Vec<_>>(), ["a.go"]);
}

#[test]
fn the_module_loader_reads_the_imports_of_a_named_file_whatever_its_build() {
    // Go's `ReadImports` as `imports.ScanFiles` calls it: every string
    // of the import declarations, and no look at the build constraint.
    let raw = |source: &str| Raw::read(source.as_bytes());
    let read =
        raw("//go:build ignore\n//go:build linux\n\npackage p\n\nimport (\n\t\"a\"\n\t\"C\"\n)\n");
    let read = read.unwrap();
    assert_eq!(read.paths, [Box::from(&b"a"[..]), Box::from(&b"C"[..])]);
    assert!(read.imports_c);
    assert_eq!(
        raw("package p\n\nvar x = 1\n").map(|raw| raw.paths.len()),
        Some(0)
    );
    // It stops at a NUL byte, also after a place the parser gives up at.
    assert_eq!(raw("package p\n\nimport \"a\"\n\0"), None);
    assert_eq!(raw("package p\n\nimport (\n\0"), None);
    assert_eq!(raw("func {\n\0"), None);
    assert!(raw("func {\n").is_some());
}
