//! The seeds of the recorder in which an editor asks for code actions,
//! with the answers of gopls: rgopls refuses by name where a producer
//! is not built yet, and gives gopls's answer everywhere else.

use super::refused::{Refused, compared};

/// The kind of a producer, what it is not built for, and how many
/// requests it refuses.
type Refusal<'a> = (&'a str, &'a str, usize);

/// The refusals of the producers of `kinds`, with what each is not
/// built for and how many requests it refuses.
fn refused(kinds: &[Refusal<'_>]) -> Refused {
    let words = |&(kind, what, count): &Refusal<'_>| {
        (
            format!("the code actions {kind} with {what} are not built yet"),
            count,
        )
    };
    kinds.iter().map(words).collect()
}

/// The rules of the request and the source actions, with editors of
/// other abilities, a generated file and a package with errors.
#[test]
fn the_seeds_that_ask_for_code_actions_get_the_answers_of_gopls() {
    assert_eq!(
        compared(include_bytes!("actioned.tsv")),
        (
            Ok(7),
            refused(&[(
                "refactor.rewrite.implementInterface",
                "dialogs with the user",
                8
            )])
        )
    );
}

/// The refactorings at every node of a file of each kind, and at
/// every token of that file.
#[test]
fn the_seeds_that_ask_for_refactorings_get_the_answers_of_gopls() {
    for (seeds, sessions) in [
        (&include_bytes!("actionedn.tsv")[..], 4),
        (&include_bytes!("actionedt.tsv")[..], 5),
    ] {
        assert_eq!(compared(seeds), (Ok(sessions), Refused::new()));
    }
}

/// The rules of `codeAction/resolve`: what it reads of the code
/// action, the commands and fixes it runs, and where it answers with
/// the command.
#[test]
fn the_seeds_that_resolve_code_actions_get_the_answers_of_gopls() {
    let words = |what: &str| (format!("resolving code actions {what} is not built yet"), 1);
    let refusals = [
        "with more than a title, a kind, a command and data",
        "with the command gopls.add_test",
        "with the fix extract_function",
        "with the fix unusedparams",
    ];
    let refused = refusals.into_iter().map(words).collect();
    assert_eq!(compared(include_bytes!("resolved.tsv")), (Ok(1), refused));
}

/// Split lines, joined lines, inverted conditions, extract variable and
/// extract every occurrence at every node of files with each place
/// gopls tells apart: resolved, and run as commands whose edits gopls
/// answers, so that its errors show. Fill switch, whose edits are in
/// the code action, at every node of a file with each kind of switch
/// and at each switch of its variants, which import `fmt` in each way.
#[test]
fn the_seeds_that_edit_get_the_answers_of_gopls() {
    for (seeds, sessions) in [
        (&include_bytes!("fillednodes.tsv")[..], 3),
        (&include_bytes!("filled.tsv")[..], 7),
        (&include_bytes!("filledv.tsv")[..], 8),
        (&include_bytes!("resolvedn.tsv")[..], 8),
        (&include_bytes!("resolvedx.tsv")[..], 7),
        (&include_bytes!("resolvedxa.tsv")[..], 4),
        (&include_bytes!("resolvedxb.tsv")[..], 4),
        (&include_bytes!("executedn.tsv")[..], 8),
        (&include_bytes!("executedx.tsv")[..], 7),
        (&include_bytes!("executedxa.tsv")[..], 7),
    ] {
        assert_eq!(compared(seeds), (Ok(sessions), Refused::new()));
    }
}

/// Fill struct: `structed.tsv` and `structeds.tsv` ask for its titles
/// at every node of a file with each kind of literal, `structedr.tsv`
/// and `structedq.tsv` resolve its fix there, and `structedv.tsv` and
/// `structedw.tsv` do both at each brace of its variants: a broken file, lib and unsafe under other names,
/// both dot-imported, and a file for Go 1.26. It also asks for the
/// titles just after each closing brace, and resolves the fix just
/// after the name of a parameter. Literals of a type parameter
/// are refused by name.
#[test]
fn the_seeds_that_fill_structs_get_the_answers_of_gopls() {
    let titles = "the code actions refactor.rewrite.fillStruct with literals of a type parameter are not built yet";
    let edits = "resolving code actions with the fix fillstruct on literals of a type parameter is not built yet";
    for (seeds, sessions, refused) in [
        (&include_bytes!("structed.tsv")[..], 5, vec![]),
        (&include_bytes!("structedr.tsv")[..], 5, vec![]),
        (&include_bytes!("structedq.tsv")[..], 5, vec![(edits, 2)]),
        (&include_bytes!("structeds.tsv")[..], 5, vec![(titles, 6)]),
        (
            &include_bytes!("structedv.tsv")[..],
            6,
            vec![(edits, 2), (titles, 6)],
        ),
        (
            &include_bytes!("structedw.tsv")[..],
            6,
            vec![(edits, 2), (titles, 6)],
        ),
    ] {
        let refused = refused
            .into_iter()
            .map(|(words, n)| (words.to_owned(), n))
            .collect();
        assert_eq!(compared(seeds), (Ok(sessions), refused));
    }
}

/// The rules of `workspace/executeCommand`, of `gopls.lsp` and of
/// `command/resolve`, with an editor that applies the edits, one that
/// refuses them and one that fails, and with every work told.
#[test]
fn the_seeds_that_run_commands_get_the_answers_of_gopls() {
    let refusals = [
        "applying fixes with the fix extract_function",
        "resolving the command gopls.modify_tags, which asks the user",
        "the method textDocument/hover inside gopls.lsp",
    ];
    let words = |what: &str| (format!("{what} is not built yet"), 1);
    let refused = refusals.into_iter().map(words).collect();
    assert_eq!(compared(include_bytes!("executed.tsv")), (Ok(4), refused));
}
