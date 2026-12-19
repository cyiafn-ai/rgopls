//! The seeds of the recorder in which an editor asks for completions,
//! with the answers of gopls: rgopls refuses by name what it does not
//! build yet, and gives gopls's answer everywhere else.

use super::refused::{Refused, compared};
use super::seeds::{Case, refused};

/// The refusals `(what, count)`: how many requests rgopls refuses
/// with `<what> is not built yet`.
fn refusals_of(refusals: &[(&str, usize)]) -> Refused {
    let words = |&(what, count): &(&str, usize)| (format!("{what} is not built yet"), count);
    refusals.iter().map(words).collect()
}

/// What literal completions are refused with.
const LITERALS: &str = "completion of literals";

/// What completions of field names in struct literals are refused
/// with.
const FIELDS: &str = "completion of field names in struct literals";

/// Every twelfth token of a file with each kind of declaration and
/// statement but its imports, in an editor of each kind, and the
/// names of a file that names an import by its own name with each
/// setting that changes a completion; then the starts of the names
/// of packages the file does not import, in files with no imports,
/// one and a block of them. rgopls refuses 36 of the 238 requests by
/// name.
#[test]
fn the_seeds_that_ask_for_completions_get_the_answers_of_gopls() {
    let seeds: [&[u8]; 6] = [
        include_bytes!("completed.tsv"),
        include_bytes!("completeds.tsv"),
        include_bytes!("completedr.tsv"),
        include_bytes!("completedl.tsv"),
        include_bytes!("completedp.tsv"),
        include_bytes!("completedu.tsv"),
    ];
    let got: Vec<_> = seeds.into_iter().map(compared).collect();
    let want = [
        (Ok(6), refusals_of(&[(LITERALS, 6)])),
        (Ok(1), refusals_of(&[(FIELDS, 2), (LITERALS, 7)])),
        (Ok(1), refusals_of(&[(FIELDS, 2), (LITERALS, 13)])),
        (Ok(1), refusals_of(&[])),
        (Ok(1), refusals_of(&[(FIELDS, 1), (LITERALS, 5)])),
        (Ok(2), refusals_of(&[])),
    ];
    assert_eq!(got, want);
}

/// gopls completes import paths, comments, package names, members
/// of packages the file does not import and postfix snippets after a
/// selector that is a statement. None of that is built. The seeds ask for none
/// of them; changed to one, each is refused.
#[test]
fn completions_that_are_not_built_are_refused() {
    let recorded = include_bytes!("completed.tsv");
    let var = "var inE = lib.New(";
    let cases: [Case<'_>; 4] = [
        (
            1,
            var,
            r#"import \\\"lib.New("#,
            "completion of import paths",
        ),
        (1, var, "// inE = lib.New(", "completion in comments"),
        (
            1,
            r#"package def\\n\\nimport \\\"example.com/defs/lib\\\"\\n\\nvar inE = lib.New("#,
            r"\\n\\n\\n\\npackage libNew(",
            "completion of package names",
        ),
        (
            2,
            r#"var inE = lib.New(\\\"e\\\").Name + lib.Other"#,
            r"func f(){ xs.\\n}\\n\\nvar xs []int",
            "postfix completion",
        ),
    ];
    refused(recorded, &cases);
    // A name that is no package of the file, before a dot.
    let unimported = [(
        0,
        r"\\tfm\\n",
        r"\\tfm.\\n",
        "completion of packages the file does not import",
    )];
    refused(include_bytes!("completedu.tsv"), &unimported);
}
