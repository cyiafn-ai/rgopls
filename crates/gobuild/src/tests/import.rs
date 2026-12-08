//! Comparisons of `Package::import` with what Go made of the same
//! directories, recorded by `tools/importfixtures`.

use std::fmt::Write as _;
use std::fs;

use gosyntax::literal::quote;
use recorded::{compare, compare_file};

use super::super::{Declared, Fault, Flavour, List, Package, Part, Scanned};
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
        let data = length.parse::<usize>().map_or_else(
            |_| Err(format!("open {dir}/{name}: no such file or directory").into()),
            |length| {
                let (data, after) = rest.split_at(length);
                rest = after;
                Ok(data)
            },
        );
        scanned.extend(Scanned::scan(name, || data));
    }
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
        let read = || {
            // Go words the reason in lower case and without the number.
            fs::read(&path).map_err(|error| {
                let reason = error.to_string().to_lowercase();
                let reason = reason.split(" (os error").next().unwrap();
                format!("open {dir}/{name}: {reason}").into()
            })
        };
        scanned.extend(Scanned::scan(name, read));
    }
    scanned
}

/// A package as the recorder's `recDump` writes one down.
fn dump(package: &Package) -> String {
    let mut text = format!(
        "Name={} BinaryOnly={}\n",
        quote(&package.name),
        package.binary_only
    );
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
    let flavour = match flavour {
        "build" => Flavour::Build,
        "index" => Flavour::Index,
        other => panic!("{other} is no flavour"),
    };
    let dir = line(&mut rest);
    let scanned = if rest == b"@disk" {
        files_on_disk(dir)
    } else {
        files(rest, dir)
    };
    dump(&Package::import(
        &context(context_line),
        flavour,
        dir,
        &scanned,
    ))
}

#[test]
fn packages_agree_with_go_on_the_seeds() {
    assert_eq!(compare(IMPORT_SEEDS, import_answer), Ok(1328));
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
