//! Tests of the runner on answers that gopls does not give when it is
//! asked to complete, made as the tests of `crafted` are.

use crate::cases::{case_file, recording};
use crate::crafted::swapped;
use crate::replay::{Match, replay};
use crate::{Outcome, Test};

/// The calls in `complete.txt` of `@complete`, `@rank` and `@snippet` at
/// the place with three completions, of `@complete` where there is none
/// but a keyword, and of the first `@acceptcompletion`.
const DOT: &str = r#""character":8}}},"id":2}"#;
const RANKED: &str = r#""character":8}}},"id":8}"#;
const SNIPPED: &str = r#""character":8}}},"id":9}"#;
const RET: &str = r#""position":{"line":14,"character":4}"#;
const ACCEPTED: &str = r#"work/b.go"},"position""#;

/// Answers that gopls does not give when it is asked to complete: the
/// call, the items, and the start of what the runner then reports.
/// `FIELDS` stands for the two fields that the place of `DOT` has, `R`
/// for the range that `@acceptcompletion` completes and `R0` for the
/// range of nothing at the start of the file. What follows `=` is a
/// whole answer.
const COMPLETIONS: [[&str; 3]; 24] = [
    [DOT, "=null", "the server completed with null"],
    [
        DOT,
        "=[]",
        "unmarshaling result: json: cannot unmarshal array into Go value of type protocol.CompletionList",
    ],
    [
        DOT,
        r#"[FIELDS,{"label":"Avocado","kind":2,"detail":"func(ripe bool) int","documentation":"Avocado is green."}]"#,
        "Passed",
    ],
    [
        DOT,
        r#"[FIELDS,{"label":"Avocado","kind":2,"detail":"func(ripe bool) int","documentation":"Avocado is green.\n"}]"#,
        "Completion(...) returned unexpected results (-want +got):",
    ],
    [
        DOT,
        r#"[FIELDS,{"label":"Avocado","kind":2,"detail":"func(ripe bool) int","documentation":{"value":"\n  Avocado is green.\n\n"}}]"#,
        "Passed",
    ],
    [
        DOT,
        r#"[FIELDS,{"label":"Avocado","kind":2,"detail":"func(ripe bool) int","documentation":null}]"#,
        "Completion(...) returned unexpected results (-want +got):",
    ],
    [
        DOT,
        "null",
        "Completion(...) returned unexpected results (-want +got):\nwant:\n  {Apple int field }\n  {Apricot string field }\n  {Avocado func(ripe bool) int method Avocado is green.}\ngot:\n  \n",
    ],
    [
        RET,
        r#"[{"label":"return","kind":14},{"label":"len","kind":3}]"#,
        "Passed",
    ],
    [
        RET,
        r#"[{"label":"return","kind":3},{"label":"lens"}]"#,
        "Completion(...) returned unexpected results (-want +got):\nwant:\n  \ngot:\n  {return  func }\n  {lens  CompletionItemKind(0) }\n",
    ],
    [
        RANKED,
        r#"[FIELDS,{"label":"Banana"},{"label":"Avocado"},{"label":"Banana"}]"#,
        "got unwanted completion: Banana | got unwanted completion: Banana\n",
    ],
    [
        RANKED,
        r#"[{"label":"Apple"},FIELDS,{"label":"Avocado"}]"#,
        "completion rankings do not match (-want +got):\nwant [\"Apple\", \"Avocado\"]\ngot  [\"Apple\", \"Apple\", \"Avocado\"]\n",
    ],
    [
        SNIPPED,
        r#"[{"label":"Avocado"}]"#,
        "snippets do not match: got:\n\"\"\nwant:\n\"Avocado(${1:})\"\n",
    ],
    [
        SNIPPED,
        r#"[{"label":"Avocado","textEdit":null}]"#,
        "snippets do not match: got:\n\"\"\nwant:\n\"Avocado(${1:})\"\n",
    ],
    [
        SNIPPED,
        r#"[{"label":"Avocado","textEdit":{"range":R,"newText":"Avocado(${1:})"}}]"#,
        "Passed",
    ],
    [
        SNIPPED,
        r#"[{"label":"Avocado","textEdit":{"newText":"a\"b"}},{"label":"Avocado","textEdit":{"newText":"Avocado(${1:})"}}]"#,
        "snippets do not match: got:\n\"a\\\"b\"\nwant:",
    ],
    [
        SNIPPED,
        r#"[{"label":"len","kind":3},{"label":"go","kind":14},{"label":"x"},{"label":"y"}]"#,
        "no completion item found matching Avocado (got: [x y])\n",
    ],
    [
        ACCEPTED,
        "[]",
        "Completion(...) did not return an item labeled \"Apricot\"\n",
    ],
    [
        ACCEPTED,
        r#"[{"label":"Apricot"}]"#,
        "Completion(...) did not return a valid edit: the item has none\n",
    ],
    [
        ACCEPTED,
        r#"[{"label":"Apricot","textEdit":{"range":R,"newText":"Apricot"}}]"#,
        "acceptcompletion: wrong file content for b.go:\n-- got --\nApricotpackage complete\n\nfunc peel(f Fruit) {\n\t_ = f.Ap //@",
    ],
    [
        ACCEPTED,
        r#"[{"label":"Apricot","textEdit":{"insert":R,"replace":R0,"newText":"Apricot"}}]"#,
        "Passed",
    ],
    [
        ACCEPTED,
        r#"[{"label":"Apricot","textEdit":{"insert":R0,"replace":R,"newText":"Apricot"}}]"#,
        "acceptcompletion: wrong file content for b.go:\n-- got --\nApricotpackage complete\n",
    ],
    [
        ACCEPTED,
        r#"[{"label":"Apple","textEdit":{"insert":R0,"newText":"x"}},{"label":"Apricot","textEdit":{"insert":R,"newText":"Apricot"},"additionalTextEdits":[{"range":R0,"newText":"// Top.\n"}]}]"#,
        "acceptcompletion: wrong file content for b.go:\n-- got --\n// Top.\npackage complete\n\nfunc peel(f Fruit) {\n\t_ = f.Apricot //@",
    ],
    [
        ACCEPTED,
        r#"[{"label":"Apricot","textEdit":{"insert":R,"newText":"Apricot"},"additionalTextEdits":[{"range":R,"newText":"x"}]}]"#,
        "ApplyProtocolEdits failed: diff has overlapping edits\n",
    ],
    [
        ACCEPTED,
        r#"[{"label":"Apricot","textEdit":{"insert":{"start":{"line":9,"character":0},"end":{"line":9,"character":0}},"newText":"x"}}]"#,
        "ApplyProtocolEdits failed: line number 9 out of range 0-6\n",
    ],
];

/// Everything that `outcome` reports, each without the place of its
/// marker and with a line end after the last.
fn reports(outcome: Outcome) -> String {
    let Outcome::Failed(reasons) = outcome else {
        return format!("{outcome:?}");
    };
    let report = |reason: &String| {
        let whole = ("", reason.as_str());
        reason.split_once("): ").unwrap_or(whole).1.to_owned()
    };
    let reports: Vec<String> = reasons.iter().map(report).collect();
    format!("{}\n", reports.join(" | "))
}

/// How the runner ends on `complete.txt` when the server answers the
/// call `asked` with a list of `items`, or with what follows `=`.
fn completed(asked: &str, items: &str) -> String {
    let range =
        |from: &str, to: &str| format!(r#"{{"start":{{"line":{from}}},"end":{{"line":{to}}}}}"#);
    let (start, end) = (r#"3,"character":7"#, r#"3,"character":9"#);
    let top = r#"0,"character":0"#;
    let items = items
        .replace(
            "FIELDS",
            r#"{"label":"Apple","kind":5,"detail":"int"},{"label":"Apricot","kind":5,"detail":"string"}"#,
        )
        .replace("R0", &range(top, top))
        .replace('R', &range(start, end));
    let list = format!(r#"{{"isIncomplete":true,"items":{items}}}"#);
    let result = items.strip_prefix('=').unwrap_or(&list);
    reports(swapped("complete.txt", asked, result))
}

#[test]
fn completions_gopls_does_not_give_are_judged_as_upstream_judges_them() {
    let mut wrong = Vec::new();
    for [asked, items, want] in COMPLETIONS {
        let got = completed(asked, items);
        if !got.starts_with(want) {
            wrong.push(format!("{items}\n  got  {got:?}\n  want {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_server_that_refuses_to_complete_ends_the_test() {
    // The test has more to report after the first `@complete`: the
    // snippet of another item is not the one that is wanted.
    let content = case_file("complete.txt").replace("snippet(dot, avocado", "snippet(dot, apple");
    let test = Test::load("complete.txt", content.as_bytes()).unwrap();
    let recording = recording("complete.txt");
    let (outcome, _) = replay(&test, &recording, Match::EditedFiles);
    let Outcome::Failed(reasons) = outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    let answer = recording
        .lines()
        .find(|line| line.ends_with(r#"]},"id":2}"#));
    let refusal = r#"< {"jsonrpc":"2.0","error":{"code":-32603,"message":"no"},"id":2}"#;
    let recording = recording.replace(answer.unwrap(), refusal);
    let (outcome, _) = replay(&test, &recording, Match::EditedFiles);
    // The recording ends before the editor has closed.
    let closing = "closing the editor: reading from the server: failed reading header line: EOF";
    let want = vec!["no".to_owned(), closing.to_owned()];
    assert_eq!(outcome, Outcome::Failed(want));
}

#[test]
fn every_kind_of_item_has_the_name_go_gives_it() {
    let kinds = "CompletionItemKind(0) text method func constructor field var type interface \
                 package property unit value enum snippet color file reference folder enumMember \
                 const struct event operator typeParam CompletionItemKind(26)";
    let numbers = (0..=26).filter(|kind| *kind != 14);
    let items: Vec<String> = numbers
        .map(|kind| format!(r#"{{"label":"k","kind":{kind}}}"#))
        .collect();
    let got = completed(RET, &format!("[{}]", items.join(",")));
    let want: Vec<String> = kinds
        .split_whitespace()
        .map(|kind| format!("  {{k  {kind} }}\n"))
        .collect();
    let want = format!(
        "Completion(...) returned unexpected results (-want +got):\nwant:\n  \ngot:\n{}",
        want.concat()
    );
    assert_eq!(got, want);
}

#[test]
fn the_names_of_the_universe_of_go_are_no_completions() {
    // What `types.Universe.Names()` is in Go 1.27.
    let universe = "any append bool byte cap clear close comparable complex complex128 complex64 \
                    copy delete error false float32 float64 imag int int16 int32 int64 int8 iota \
                    len make max min new nil panic print println real recover rune string true \
                    uint uint16 uint32 uint64 uint8 uintptr";
    let item = |label: &str| format!(r#"{{"label":"{label}","kind":3}}"#);
    let items: Vec<String> = universe.split_whitespace().map(item).collect();
    assert_eq!(items.len(), 44);
    assert_eq!(completed(RET, &format!("[{}]", items.join(","))), "Passed");
    for other in ["Any", "int6", "uint128", "nill", ""] {
        let got = completed(RET, &format!("[{}]", item(other)));
        assert!(
            got.starts_with("Completion(...) returned"),
            "{other}: {got}"
        );
    }
}
