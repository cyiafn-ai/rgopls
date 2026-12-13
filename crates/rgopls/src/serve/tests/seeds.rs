//! The seeds of the recorder: sessions that are committed with the
//! answers of gopls, one file a subject, so that the gate compares
//! without gopls. `record.sh seeds` writes the files.

use super::sessions::answer;

/// Every seed of the recorder about the session itself gets the answer
/// of gopls. `record.sh seeds` writes the file.
#[test]
fn the_seeds_get_the_answers_of_gopls() {
    let recorded = include_bytes!("sessions.tsv");
    // A session that goes wrong is waited for, so they run side by side.
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(103));
}

/// So does every seed about the settings: those an editor sends with
/// `initialize`, and those the server asks for when they change.
#[test]
fn the_seeds_with_settings_get_the_answers_of_gopls() {
    let recorded = include_bytes!("settings.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(55));
}

/// And every seed about the work gopls tells an editor of, which is
/// under a token that the editor makes or by messages for its user.
#[test]
fn the_seeds_with_progress_get_the_answers_of_gopls() {
    let recorded = include_bytes!("progress.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(22));
}

/// And every seed about the files an editor opens, changes, saves
/// and closes, and those that change on disk, in a world without a
/// `go` command.
#[test]
fn the_seeds_with_documents_get_the_answers_of_gopls() {
    let recorded = include_bytes!("documents.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(48));
}

/// And every seed about the folders an editor names.
#[test]
fn the_seeds_with_folders_get_the_answers_of_gopls() {
    let recorded = include_bytes!("folders.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(33));
}

/// And every seed with a `go` command that does not tell the Go
/// environment of a folder: it is asked what gopls asks, where and
/// with the variables gopls gives it, and no further once an answer
/// is none.
#[cfg(unix)]
#[test]
fn the_seeds_with_a_go_command_get_the_answers_of_gopls() {
    let recorded = include_bytes!("goenv.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(30));
}

/// And every seed with a `go` command that tells the Go environment
/// of a folder: the server makes a view of the folder, asks the
/// command for its packages as gopls does, and says what gopls says
/// when the command lists none.
#[cfg(unix)]
#[test]
fn the_seeds_with_loads_get_the_answers_of_gopls() {
    let recorded = include_bytes!("loads.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(58));
}

/// So does every seed with more of what views do: old releases of Go,
/// workspace files, folders taken for added and registrations.
#[cfg(unix)]
#[test]
fn the_seeds_with_views_get_the_answers_of_gopls() {
    let recorded = include_bytes!("kept.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(26));
}

/// And every seed in which files are opened, changed, saved and closed
/// in folders with views whose packages do not load.
#[cfg(unix)]
#[test]
fn the_seeds_with_files_in_views_get_the_answers_of_gopls() {
    let recorded = include_bytes!("files.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(35));
}

/// And every seed about what the `go` command is asked for an open
/// file and when it is asked for everything anew: programs of one
/// file, the files a load depends on, a diagnosis that is given up.
#[cfg(unix)]
#[test]
fn the_seeds_with_files_asked_about_get_the_answers_of_gopls() {
    let recorded = include_bytes!("asked.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(20));
}

/// And every seed about folders with views that the editor takes
/// away, and about views that are made while files are open.
#[cfg(unix)]
#[test]
fn the_seeds_with_folders_taken_away_get_the_answers_of_gopls() {
    let recorded = include_bytes!("taken.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(14));
}

/// And every seed about settings that change while folders have
/// views.
#[cfg(unix)]
#[test]
fn the_seeds_with_settings_changed_under_views_get_the_answers_of_gopls() {
    let recorded = include_bytes!("retuned.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(16));
}

/// And every seed with a `go` command that lists packages, none of
/// them one a view works on: the view keeps a graph of them, and an
/// open file without a package is told why.
#[cfg(unix)]
#[test]
fn the_seeds_with_listed_packages_get_the_answers_of_gopls() {
    let recorded = include_bytes!("landed.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(30));
}

/// And every seed in which a change makes packages of a view stale:
/// the view drops them and asks the `go` command for them again by
/// their paths.
#[cfg(unix)]
#[test]
fn the_seeds_with_stale_packages_get_the_answers_of_gopls() {
    let recorded = include_bytes!("reloaded.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(25));
}

/// And every seed in which an editor asks for the folding ranges of
/// files: with and without a view, of open files and files on disk,
/// and of files that are no Go files or cannot be read.
#[cfg(unix)]
#[test]
fn the_seeds_with_folding_ranges_get_the_answers_of_gopls() {
    let recorded = include_bytes!("folded.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(20));
}

/// And every seed in which an editor asks for selection ranges: in
/// every state of the session, of files on disk and open, of files of
/// other kinds, at places that are not in the file, and so deep that
/// gopls cannot write the answer.
#[cfg(unix)]
#[test]
fn the_seeds_with_selection_ranges_get_the_answers_of_gopls() {
    let recorded = include_bytes!("selected.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(9));
}

/// And every seed in which an editor asks for document symbols: in
/// every state of the session, of files on disk and open, of files of
/// other kinds or that cannot be read, of files with syntax errors, as
/// a tree and as a flat list.
#[cfg(unix)]
#[test]
fn the_seeds_with_document_symbols_get_the_answers_of_gopls() {
    let recorded = include_bytes!("symbolled.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(9));
}

/// And every seed in which an editor asks for the edits that format a
/// file: Go files clean, messy, broken and with bytes that are not
/// UTF-8, `go.mod` and `go.work` files, files of other kinds or that
/// cannot be read, and gofumpt.
#[cfg(unix)]
#[test]
fn the_seeds_with_formatting_get_the_answers_of_gopls() {
    let recorded = include_bytes!("formatted.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(9));
}

/// What the editor sends in the session at `place` of the records
/// `recorded`, as the recorder wrote it.
fn input_of(recorded: &[u8], place: usize) -> String {
    let lines = recorded.split(|&byte| byte == b'\n');
    let record = lines.filter(|line| !line.is_empty()).nth(place).unwrap();
    let quoted = record.split(|&byte| byte == b'\t').next().unwrap();
    let input = gosyntax::literal::unquote_bytes(quoted).unwrap();
    String::from_utf8(input.into_owned()).unwrap()
}

/// The answers of the session `input` with every `old` in it replaced
/// by `new`, which must change it.
fn answer_after(input: &str, old: &str, new: &str) -> String {
    let changed = input.replace(old, new);
    assert_ne!(changed, input, "{old}");
    answer(changed.as_bytes())
}

/// `decl` after a declaration that the type checker does not check
/// yet, so that the package of its file is not checked: an interface
/// of thirteen methods, two of one name, which Go sorts in an order
/// of its own.
pub fn unchecked(decl: &str) -> String {
    let face = "interface{ m0(); m1(); m2(); m3(); m4(); m5(); m6(); m7(); m8(); m9(); m10(); m11(); m0() }";
    format!("type _ {face}; {decl}")
}

/// A session by its place in a file of records, a text of it, the
/// text to put there, and what rgopls then says is not built.
pub type Case<'a> = (usize, &'a str, &'a str, &'a str);

/// Checks that each of `cases` is refused: the session at a place of
/// the records `recorded`, with a text of it replaced by another, is
/// answered with what rgopls says of the thing named last.
pub fn refused(recorded: &[u8], cases: &[Case<'_>]) {
    for &(place, old, new, what) in cases {
        let answered = answer_after(&input_of(recorded, place), old, new);
        // The answers are quoted as Go quotes a string.
        let refusal = format!(r#"\"message\":\"rgopls: {what} "#);
        assert!(answered.contains(&refusal), "{what}: {answered}");
    }
}

/// gopls formats a Go file without errors with gofumpt when the setting
/// `gofumpt` is on, which is not ported. The last seed with formatting
/// has the setting and a broken file, which gofmt formats; made clean,
/// the file is refused.
#[cfg(unix)]
#[test]
fn formatting_with_gofumpt_is_refused() {
    let input = input_of(include_bytes!("formatted.tsv"), 8);
    assert!(input.contains("gofumpt"), "{input}");
    let answered = answer_after(&input, "if x", "x()");
    assert!(
        answered.contains("rgopls: formatting with gofumpt is not built yet"),
        "{answered}"
    );
}

/// And every seed in which gopls checks the types of packages: what
/// the type checker says of them is published as gopls publishes it.
#[cfg(unix)]
#[test]
fn the_seeds_with_types_get_the_answers_of_gopls() {
    let recorded = include_bytes!("typed.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(23));
}

/// And every seed in which an editor asks for highlights: in every
/// state of the session, of files on disk and open, with and without
/// a range, at places outside the file, of files of other kinds and
/// without a package, in a package made for a test, in broken files,
/// right after a change, and of each kind of thing gopls highlights.
#[cfg(unix)]
#[test]
fn the_seeds_with_highlights_get_the_answers_of_gopls() {
    let recorded = include_bytes!("highlit.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(22));
}

/// And every seed in which an editor asks for definitions: in every
/// state of the session, of files on disk and open, with and without
/// a range, at places outside the file, of files of other kinds and
/// without a package, in a package made for a test, in a broken
/// file, right after a change, at imports that are not listed, and
/// at every token of a package that imports a library, `unsafe` and
/// a function in assembly.
#[cfg(unix)]
#[test]
fn the_seeds_with_definitions_get_the_answers_of_gopls() {
    let recorded = include_bytes!("defined.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(19));
}

/// And every seed in which an editor asks for references: in every
/// state of the session, of files on disk and open, to names in
/// their package, in the packages that import it and in those
/// further off, with the declarations and without, to a package by
/// its name, with the tests of a package listed, with a range, at
/// places outside the file, of files of other kinds and without a
/// package, in a broken file and right after a change.
#[cfg(unix)]
#[test]
fn the_seeds_with_references_get_the_answers_of_gopls() {
    let recorded = include_bytes!("referenced.tsv");
    assert_eq!(recorded::compare_on(8, recorded, answer), Ok(11));
}

/// And every seed that asks for the references at every token of
/// the packages that use a library, and of the library, its tests
/// and the package between.
#[cfg(unix)]
#[test]
fn the_seeds_with_references_at_every_token_get_the_answers_of_gopls() {
    let users: &[u8] = include_bytes!("swept.tsv");
    assert_eq!(recorded::compare_on(8, users, answer), Ok(5));
    let library: &[u8] = include_bytes!("sweptlib.tsv");
    assert_eq!(recorded::compare_on(8, library, answer), Ok(6));
}

/// gopls highlights assembly and template files with parsers of its
/// own, checks the types of every package, also of one the `go`
/// command found something wrong with, and logs the tenth change of
/// its repair of a file, none of which is built. The seeds ask about
/// a text file, a Go file opened as plain text and a package without
/// type parameters that the `go` command lists plainly and that
/// parses; changed to an assembly file, a template, a function with a
/// type parameter, a package listed with an error and a file whose
/// repair does not end, each is refused.
#[cfg(unix)]
#[test]
fn highlights_that_are_not_built_are_refused() {
    let recorded = include_bytes!("highlit.tsv");
    let cases = [
        (
            4,
            "typed/f.txt",
            "typed/x.s",
            "highlights in assembly files",
        ),
        (5, "plaintext", "gotmpl", "highlights in template files"),
        (
            2,
            "func F() int",
            &unchecked("func F() int"),
            "checking the types of packages",
        ),
        (
            2,
            r#"\"Name\":\"typed\",\"GoFiles\""#,
            r#"\"Name\":\"typed\",\"Error\":{\"Pos\":\"\",\"Err\":\"wrong\"},\"GoFiles\""#,
            "checking the types of packages",
        ),
        (
            2,
            "func F() int { return Helper() }",
            r"func f() {\\nif a\\nif b\\nif c\\nif d\\nif e\\nif f\\nif g\\nif h\\nif i\\nif j\\nif k\\n}",
            "highlights in a file that gopls changes ten times",
        ),
    ];
    refused(recorded, &cases);
}

/// gopls finds definitions in assembly and template files with
/// parsers of its own, looks for the names of linkname and embed
/// directives and of doc links, checks the types of every package,
/// logs the tenth change of its repair of a file, names the folder
/// of a view without the package `builtin` as the editor wrote it,
/// answers with positions of its own for a file whose package clause
/// is broken, and dies of a `builtin` file whose `error` has no
/// method, none of which is built. The seeds ask about none of them; changed to one,
/// each is refused.
#[cfg(unix)]
#[test]
fn definitions_that_are_not_built_are_refused() {
    let recorded = include_bytes!("defined.tsv");
    let line = r"\\t\\treturn t.N + n, nil";
    let sum = unchecked("func sum(xs ...int)");
    let cases = [
        (4, "defs/f.txt", "defs/x.s", "definitions in assembly files"),
        (5, "plaintext", "gotmpl", "definitions in template files"),
        (
            2,
            line,
            "//go:linknames t.N + n, nil",
            "definitions of linkname directives",
        ),
        (
            2,
            line,
            "//go:embed t.N + n, nil",
            "definitions of embed directives",
        ),
        (
            2,
            line,
            "// [t.N] + n, nil",
            "definitions of doc links in comments",
        ),
        (
            2,
            "func sum(xs ...int)",
            &sum,
            "checking the types of packages",
        ),
        (
            2,
            "// E is embedded.",
            r"func f() {\\nif a\\nif b\\nif c\\nif d\\nif e\\nif f\\nif g\\nif h\\nif i\\nif j\\nif k\\n}",
            "definitions in a file that gopls changes ten times",
        ),
        (
            1,
            r#"\"ImportPath\":\"builtin\""#,
            r#"\"ImportPath\":\"built/in\""#,
            "definitions of built-ins without the package builtin",
        ),
        (
            8,
            r"\\npackage lib\\n\\n// Named has a name.",
            r"\\nackage lib\\n\\n// Named has a name.",
            "definitions in a file without a package clause",
        ),
        (
            10,
            r"type error interface {\\n\\tError() string\\n\\tMore()\\n}",
            "type error int",
            "gopls dies of a builtin file",
        ),
    ];
    refused(recorded, &cases);
}

/// gopls finds references in assembly, template and `go.mod` files
/// with readers of its own, finds the methods that correspond to a
/// method through interfaces, reads the assembly of a package for
/// the names of its scope, checks the types of every package, and
/// logs the tenth change of its repair of a file, none of which is
/// built. The seeds ask about none of them; changed to one, each is
/// refused.
#[cfg(unix)]
#[test]
fn references_that_are_not_built_are_refused() {
    let recorded = include_bytes!("referenced.tsv");
    let root = r#"\"Name\":\"ref\",\"GoFiles\""#;
    let cases = [
        (6, "refs/f.txt", "refs/x.s", "references in assembly files"),
        (7, "plaintext", "gotmpl", "references in template files"),
        (6, "refs/f.txt", "refs/go.mod", "references in go.mod files"),
        (
            9,
            r"// Count counts.\\nvar Count = 1",
            r"func (Named\\n)   M() {}; var Count = 1",
            "references to methods",
        ),
        (
            1,
            root,
            r#"\"Name\":\"ref\",\"SFiles\":[\"../defs/a.s\"],\"GoFiles\""#,
            "references in packages with assembly files",
        ),
        (
            1,
            root,
            r#"\"Name\":\"ref\",\"Error\":{\"Pos\":\"\",\"Err\":\"wrong\"},\"GoFiles\""#,
            "checking the types of packages",
        ),
        (
            8,
            r"func broken( {\\n\\tvar x int\\n\\treturn x\\n}",
            r"func f() {\\nif a\\nif b\\nif c\\nif d\\nif e\\nif f\\nif g\\nif h\\nif i\\nif j\\nif k\\n}",
            "references in a file that gopls changes ten times",
        ),
    ];
    refused(recorded, &cases);
    // Assembly can name only what other packages see of a package
    // scope: a name of the library that the root package imports is
    // refused for the root package's assembly, and a field and a name
    // of the library that no other package sees are answered.
    let (_, old, new, what) = cases[4];
    let answered = answer_after(&input_of(recorded, 1), old, new);
    let refusal = format!(r#"rgopls: {what} are not built yet\"}},\"id\":1}}"#);
    assert!(answered.contains(&refusal), "{answered}");
    for id in [5, 6] {
        let refusal = format!(r#" are not built yet\"}},\"id\":{id}}}"#);
        assert!(!answered.contains(&refusal), "{id}: {answered}");
        assert!(
            answered.contains(&format!(r#"}}}}}}],\"id\":{id}}}"#)),
            "{id}: {answered}"
        );
    }
}

/// A package to search is checked only if a file of it holds the
/// name asked about. The package with a type parameter, which is
/// not checked here, is listed in place of the package on top, which
/// imports the package between: a name of that one which neither
/// holds is then answered as before.
#[cfg(unix)]
#[test]
fn references_leave_a_package_without_the_name_unchecked() {
    let input = input_of(include_bytes!("referenced.tsv"), 1);
    let to = |id: u32, answers: &str| {
        let end = format!(r#"\"id\":{id}}}""#);
        let line = answers.lines().find(|line| line.ends_with(&end));
        line.map(str::to_owned)
    };
    let listed =
        r#"/refs/top\",\"Name\":\"top\",\"GoFiles\":[\"t.go\"],\"CompiledGoFiles\":[\"t.go\"]"#;
    let unchecked =
        r#"/refs/gen\",\"Name\":\"gen\",\"GoFiles\":[\"g.go\"],\"CompiledGoFiles\":[\"g.go\"]"#;
    let before = answer(input.as_bytes());
    let after = answer_after(&input, listed, unchecked);
    let found = to(23, &before);
    assert!(
        found.as_ref().is_some_and(|line| line.contains("mid/m.go")),
        "{before}"
    );
    assert_eq!(to(23, &after), found, "{after}");
}
