//! The seeds of the recorder in which an editor asks for hovers, with
//! the answers of gopls, and what rgopls says where a hover is not
//! built.

use super::seeds::{self, Case, refused};
use super::sessions::answer;

/// Every seed in which an editor asks for hovers: in every state of
/// the session, at every return of files on disk and open, with and
/// without a range, at places where gopls shows nothing, at places
/// outside the file, of files of other kinds and without a package,
/// in a broken file, right after a change, and in every format and
/// with every detail an editor can ask for.
#[test]
fn the_seeds_with_hovers_get_the_answers_of_gopls() {
    let recorded = include_bytes!("hovered.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(27));
}

/// gopls shows something in assembly, template, `go.mod` and
/// `go.work` files with readers of its own. It checks every package
/// and logs the tenth change of its repair of a file. None of that
/// is built. The seeds ask about none of them; changed to one, each
/// is refused.
#[test]
fn hovers_in_files_that_are_not_built_are_refused() {
    let recorded = include_bytes!("hovered.tsv");
    let stuck = r"func none() {\\nif a\\nif b\\nif c\\nif d\\nif e\\nif f\\nif g\\nif h\\nif i\\nif j\\nif k\\n}";
    let unchecked = "checking the types of packages";
    let one = seeds::unchecked("func one() int");
    let cases: [Case<'_>; 6] = [
        (6, "defs/f.txt", "defs/x.s", "hovers in assembly files"),
        (7, "plaintext", "gotmpl", "hovers in template files"),
        (6, "defs/f.txt", "defs/go.mod", "hovers in go.mod files"),
        (6, "defs/f.txt", "defs/go.work", "hovers in go.work files"),
        (2, "func one() int", &one, unchecked),
        (
            2,
            r"func none() {\\n\\treturn\\n}",
            stuck,
            "hovers in a file that gopls changes ten times",
        ),
    ];
    refused(recorded, &cases);
}

/// gopls shows what a directive or a doc link names, and fails on a
/// type switch with a case that has no type. None of that is built.
#[test]
fn hovers_of_directives_and_cases_are_refused() {
    let recorded = include_bytes!("hovered.tsv");
    let first = r"\\treturn 1\\n";
    let cases: [Case<'_>; 3] = [
        (
            2,
            first,
            r"//go:linkname one b.c\\n",
            "hovers of linkname directives",
        ),
        (
            2,
            first,
            r"//go:embed f.txt\\n",
            "hovers of embed directives",
        ),
        (
            2,
            first,
            r"// See [one].\\n",
            "hovers of doc links in comments",
        ),
    ];
    refused(recorded, &cases);
    let untyped = (
        0,
        "case Sized: // c",
        "case Unknown: // c",
        "hovers of type-switch cases",
    );
    refused(include_bytes!("hoveredcase.tsv"), &[untyped]);
}

/// Every seed in which an editor asks for the hover of an expression
/// that is no name and no constant: at each such expression of a
/// file with every kind of them, in every format and with every
/// detail, and in files that import a library by two names, by a
/// dot, by a name before a blank import and by no name.
#[test]
fn the_seeds_with_hovers_of_expressions_get_the_answers_of_gopls() {
    let recorded = include_bytes!("hoveredexpr.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(21));
}

/// Every seed in which an editor asks for the hover of a variable:
/// of the package with each place of a doc comment, local ones of
/// every kind of declaration, of a library imported by two names and
/// by one, the name of a type switch and its clauses, variables in
/// selectors, in every format and with every detail, with links off
/// and to other sites, and in a test file, which gopls links nowhere.
#[test]
fn the_seeds_with_hovers_of_variables_get_the_answers_of_gopls() {
    let sessions = recorded::compare_on(8, include_bytes!("hoveredvar.tsv"), answer);
    assert_eq!(sessions, Ok(17));
}

/// The seeds in which an editor asks for the hovers of fields: their
/// tags, sizes and offsets at their declarations, the embedded fields
/// a selection goes through, and the type a link names.
#[test]
fn the_seeds_with_hovers_of_fields_get_the_answers_of_gopls() {
    let sessions = recorded::compare_on(8, include_bytes!("hoveredfield.tsv"), answer);
    assert_eq!(sessions, Ok(6));
}

/// The seed sessions of `hoveredpkg.tsv` get gopls's hovers of
/// packages: a package clause with a doc comment in a file that asks
/// for an older Go and in one that does not, a package without one,
/// imports under the package's own name, another name, `_` and `.`, of
/// `unsafe` and of a package the go command does not list, uses of
/// those names, in five formats and details, the clause of a package
/// whose path is not its module's, and the link of a name with
/// `GOPRIVATE` and with a module of a version replaced by another.
#[test]
fn the_seeds_with_hovers_of_packages_get_the_answers_of_gopls() {
    let sessions = recorded::compare_on(8, include_bytes!("hoveredpkg.tsv"), answer);
    assert_eq!(sessions, Ok(8));
}

/// The seed sessions of `hoveredtype.tsv` get gopls's hovers of types:
/// their declarations with comments, tags and sizes, waste, promoted
/// fields, methods of values and pointers, interfaces with embedded
/// ones, aliases of defined types in this file, another file and
/// another package, generic types, a type parameter and a local type,
/// in each detail and in plain text.
#[test]
fn the_seeds_with_hovers_of_types_get_the_answers_of_gopls() {
    let sessions = recorded::compare_on(8, include_bytes!("hoveredtype.tsv"), answer);
    assert_eq!(sessions, Ok(5));
}

/// The seeds in which an editor asks for the hovers of functions,
/// methods, constants and labels: the receivers of methods, the
/// declarations of constants beside their values, and their links.
#[test]
fn the_seeds_with_hovers_of_functions_get_the_answers_of_gopls() {
    let sessions = recorded::compare_on(8, include_bytes!("hoveredfunc.tsv"), answer);
    assert_eq!(sessions, Ok(5));
}

/// The seed sessions of `hoveredbuiltin.tsv` get gopls's hovers of
/// built-ins: their declarations in the file of the built-ins, opened
/// by the editor or read from disk, with the comments of their specs
/// and fields, the made-up types written as common ones, the method
/// of `error`, names of `unsafe`, a name the file does not declare,
/// and names in that file itself.
#[test]
fn the_seeds_with_hovers_of_built_ins_get_the_answers_of_gopls() {
    let sessions = recorded::compare_on(8, include_bytes!("hoveredbuiltin.tsv"), answer);
    assert_eq!(sessions, Ok(6));
}

/// The seed sessions of `hoveredcase.tsv` get gopls's hovers of the
/// clauses of type switches: over interfaces of the package and of a
/// library, sealed or not, with types that implement them by value and
/// by pointer, generic and unexported ones, over aliases, `error` and
/// `any`, with clauses that are concrete, eclipsed, interfaces, `nil`
/// and `default`. Those of `hoveredconst.tsv` get its hovers of
/// constant expressions at every byte: rune literals, numbers to other
/// bases, the escape sequences of strings, raw strings, and values of
/// every kind.
#[test]
fn the_seeds_with_hovers_of_cases_and_constants_get_the_answers_of_gopls() {
    let cases = recorded::compare_on(8, include_bytes!("hoveredcase.tsv"), answer);
    assert_eq!(cases, Ok(4));
    let constants = recorded::compare_on(8, include_bytes!("hoveredconst.tsv"), answer);
    assert_eq!(constants, Ok(12));
}

/// gopls shows fields with their tags, sizes and offsets, links a
/// name in a selection through embedded fields to the type it is
/// promoted from, resolves the doc links of a doc comment to places,
/// and links to the documentation it serves itself. None of that is
/// built. The seeds have none of them; changed to one, each is
/// refused, the doc comment of a package too.
#[test]
fn hovers_with_resolved_links_are_refused() {
    let package = (
        0,
        "It has a second paragraph.",
        "It has a [link].",
        "hovers of names whose doc comment",
    );
    refused(include_bytes!("hoveredpkg.tsv"), &[package]);
    let recorded = include_bytes!("hoveredvar.tsv");
    let off = r#"\"linksInHover\":false"#;
    let cases: [Case<'_>; 2] = [
        (
            0,
            "// x is local.",
            "// x is [Local].",
            "hovers of names whose doc comment",
        ),
        (
            7,
            off,
            r#"\"linksInHover\":\"gopls\""#,
            "links to the documentation gopls serves",
        ),
    ];
    refused(recorded, &cases);
}
