//! The seeds of the recorder in which an editor asks for code actions,
//! with the answers of gopls: rgopls refuses by name where a producer
//! is not built yet, and gives gopls's answer everywhere else.

use std::collections::BTreeMap;
use std::sync::Mutex;

use super::refused::refusals;
use super::sessions::answer;

/// How many times each refusal was given.
type Refused = BTreeMap<String, usize>;

/// How many sessions `recorded` has, if rgopls answers each as gopls
/// does or refuses by name, and the words of the refusals.
fn compared(recorded: &[u8]) -> (Result<usize, String>, Refused) {
    let refused = Mutex::new(Refused::new());
    let same = |go: &[u8], got: &[u8]| {
        let Some(words) = refusals(go, got) else {
            return false;
        };
        if let Ok(mut refused) = refused.lock() {
            for one in words {
                *refused.entry(one).or_default() += 1;
            }
        }
        true
    };
    let sessions = recorded::compare_on_by(8, recorded, answer, same);
    (sessions, refused.into_inner().unwrap_or_default())
}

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

/// What filling a struct literal is not built for.
const FIELDS: &str = "the fields of struct literals";

/// The rules of the request and the source actions, with editors of
/// other abilities, a generated file and a package with errors.
#[test]
fn the_seeds_that_ask_for_code_actions_get_the_answers_of_gopls() {
    assert_eq!(
        compared(include_bytes!("actioned.tsv")),
        (
            Ok(7),
            refused(&[
                ("refactor.rewrite.fillStruct", FIELDS, 6),
                (
                    "refactor.rewrite.implementInterface",
                    "dialogs with the user",
                    7
                ),
            ])
        )
    );
}

/// Whether `recorded` has `sessions` sessions that rgopls answers as
/// gopls does, but for `fields` refusals to fill a struct literal.
fn refactors(recorded: &[u8], sessions: usize, fields: usize) {
    let refusals = refused(&[("refactor.rewrite.fillStruct", FIELDS, fields)]);
    assert_eq!(compared(recorded), (Ok(sessions), refusals));
}

/// The refactorings at every node of a file of each kind.
#[test]
fn the_seeds_that_ask_for_refactorings_of_every_node_get_the_answers_of_gopls() {
    refactors(include_bytes!("actionedn.tsv"), 4, 17);
}

/// The refactorings at every token of that file.
#[test]
fn the_seeds_that_ask_for_refactorings_at_every_token_get_the_answers_of_gopls() {
    refactors(include_bytes!("actionedt.tsv"), 5, 14);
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
