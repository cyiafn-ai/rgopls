//! Tests of the runner on answers that gopls does not give about call
//! and type hierarchies, what a rename would rename and what a name
//! resolves to, made as the tests of `crafted` are.

use crate::crafted::{misjudged, range_json, reports, swapped_edited};

/// The first call in `walk.txt` of each kind, the call about a rename
/// whose marker gives no span, and the one whose marker wants none.
const CALLS: &str = r#""textDocument/prepareCallHierarchy""#;
const INCOMING: &str = r#""callHierarchy/incomingCalls""#;
const OUTGOING: &str = r#""callHierarchy/outgoingCalls""#;
const TYPES: &str = r#""textDocument/prepareTypeHierarchy""#;
const SUBTYPES: &str = r#""typeHierarchy/subtypes""#;
const SUPERTYPES: &str = r#""typeHierarchy/supertypes""#;
const RENAME: &str = r#""textDocument/prepareRename""#;
const RENAME_FREE: &str = r#""character":18}}},"id":17}"#;
const RENAME_NONE: &str = r#""character":35}}},"id":18}"#;
const RESOLVE: &str = r#""gopls.resolve_target""#;

/// What the first `@resolvetarget` wants, as a report shows it.
const WANTED: &str = "unexpected ResolveTarget results (-want +got):\nwant: {example.com/walk Square {file://$ROOT/work/a.go 4:5-4:11}}\ngot:  ";

/// Answers that gopls does not give: the call, the answer, and the start
/// of what the runner then reports. An answer after `!` is the message
/// of an error. `U/` stands for the address of the working directory,
/// `R0` for the range of nothing at the start of a file, `FAR` for a
/// range past its end, and `TOP`, `BOTTOM`, `SQUARE` and `CIRCLE` for
/// the ranges of those names in `a.go`.
const ANSWERS: [[&str; 3]; 41] = [
    // The test goes on after the report, to a call that the recording
    // does not have there.
    [
        CALLS,
        "!no",
        "PrepareCallHierarchy failed: no | reading from the server",
    ],
    [
        CALLS,
        "null",
        "PrepareCallHierarchy returned 0 items, want exactly 1 | ",
    ],
    [
        CALLS,
        "[{},{}]",
        "PrepareCallHierarchy returned 2 items, want exactly 1 | ",
    ],
    [
        CALLS,
        r#"[{"uri":"file:///x.go","range":TOP}]"#,
        "PrepareCallHierarchy found call {file:///x.go 12:5-12:8}, want {file://$ROOT/work/a.go 14:5-14:11} | ",
    ],
    [
        CALLS,
        r#"[{"uri":"U/a.go"}]"#,
        "PrepareCallHierarchy found call {file://$ROOT/work/a.go 0:0-0:0}, want {file://$ROOT/work/a.go 14:5-14:11} | ",
    ],
    [
        CALLS,
        r#"[{"range":TOP}]"#,
        "PrepareCallHierarchy found call { 12:5-12:8}, want {file://$ROOT/work/a.go 14:5-14:11} | ",
    ],
    [INCOMING, "!no", "call hierarchy failed: no\n"],
    [
        INCOMING,
        "null",
        "incomingcalls failed: incorrect result locations: (got 0, want 1):\ngot: []\nwant: [\n",
    ],
    [
        INCOMING,
        r#"[{"from":{"uri":"U/a.go","range":TOP},"fromRanges":[]}]"#,
        "Passed",
    ],
    [
        INCOMING,
        r#"[{"to":{"uri":"U/a.go","range":TOP}}]"#,
        "unable to find { 0:0-0:0} in test archive | incomingcalls failed: incorrect result locations: (got 1, want 1):\n",
    ],
    [
        OUTGOING,
        r#"[{"to":{"uri":"U/a.go","range":BOTTOM}}]"#,
        "Passed",
    ],
    [
        OUTGOING,
        r#"[{"from":{"uri":"U/a.go","range":BOTTOM}}]"#,
        "unable to find { 0:0-0:0} in test archive | outgoingcalls failed: incorrect result locations: (got 1, want 1):\n",
    ],
    // A place the file does not have is reported, and shown at zeros.
    [
        OUTGOING,
        r#"[{"to":{"uri":"U/a.go","range":FAR}}]"#,
        "error formatting location {file://$ROOT/work/a.go 99:0-99:0}: line number 99 out of range 0-31 | outgoingcalls failed: incorrect result locations: (got 1, want 1):\ngot: [\n    \"a.go:0:0 (walk.txt:13:0)\",\n]",
    ],
    [
        TYPES,
        "!no",
        "PrepareTypeHierarchy failed: no | reading from the server",
    ],
    [
        TYPES,
        "[]",
        "PrepareTypeHierarchy returned 0 items, want exactly 1 | ",
    ],
    [
        TYPES,
        r#"[{"uri":"file:///x.go"}]"#,
        "PrepareTypeHierarchy found type {file:///x.go 0:0-0:0}, want {file://$ROOT/work/a.go 2:5-2:10} | ",
    ],
    [SUBTYPES, "!no", "type hierarchy failed: no\n"],
    [
        SUBTYPES,
        "null",
        "type hierarchy: unexpected results (-want +got):\nwant: {file://$ROOT/work/a.go 8:5-8:11} {file://$ROOT/work/a.go 4:5-4:11}\ngot:  \n",
    ],
    [
        SUBTYPES,
        r#"[{"uri":"U/a.go","range":SQUARE},{"uri":"U/a.go","range":CIRCLE}]"#,
        "type hierarchy: unexpected results (-want +got):\nwant: {file://$ROOT/work/a.go 8:5-8:11} {file://$ROOT/work/a.go 4:5-4:11}\ngot:  {file://$ROOT/work/a.go 4:5-4:11} {file://$ROOT/work/a.go 8:5-8:11}\n",
    ],
    [
        SUBTYPES,
        r#"[{"uri":"U/a.go","range":CIRCLE},{"uri":"U/a.go","range":SQUARE,"name":"x"}]"#,
        "Passed",
    ],
    [SUPERTYPES, "!no", "type hierarchy failed: no\n"],
    [RENAME, "!no", "no | closing the editor"],
    [
        RENAME,
        "null",
        "mismatching PrepareRename result:\nwant: &{4:5-4:11 Square}\ngot:  <nil>\n",
    ],
    [
        RENAME,
        "[]",
        "unmarshaling result: json: cannot unmarshal array into Go value of type protocol.PrepareRenamePlaceholder | closing the editor",
    ],
    [
        RENAME,
        "{}",
        "mismatching PrepareRename result:\nwant: &{4:5-4:11 Square}\ngot:  &{0:0-0:0 }\n",
    ],
    [
        RENAME,
        r#"{"range":SQUARE,"placeholder":"Square","defaultBehavior":true}"#,
        "Passed",
    ],
    [RENAME_FREE, r#"{"placeholder":"Area"}"#, "Passed"],
    [
        RENAME_FREE,
        r#"{"range":R0,"placeholder":"Are"}"#,
        "mismatching PrepareRename result:\nwant: &{0:0-0:0 Area}\ngot:  &{0:0-0:0 Are}\n",
    ],
    [RENAME_FREE, "null", "the server prepares no rename\n"],
    [
        RENAME_NONE,
        "{}",
        "PrepareRename(...) = &{0:0-0:0 }, want nil\n",
    ],
    [RESOLVE, "null", WANTED],
    [RESOLVE, r#"{"matches":null}"#, WANTED],
    [RESOLVE, "{}", WANTED],
    [RESOLVE, r#"{"matches":[]}"#, WANTED],
    [
        RESOLVE,
        "[]",
        "failed to unmarshal result: json: cannot unmarshal array into Go value of type command.ResolveTargetResult\n",
    ],
    [
        RESOLVE,
        r#""x""#,
        "failed to unmarshal result: json: cannot unmarshal string into Go value of type command.ResolveTargetResult\n",
    ],
    [
        RESOLVE,
        r#"{"matches":[{"name":"Square","location":{"uri":"U/a.go","range":SQUARE}}]}"#,
        "unexpected ResolveTarget results (-want +got):\nwant: {example.com/walk Square {file://$ROOT/work/a.go 4:5-4:11}}\ngot:  { Square {file://$ROOT/work/a.go 4:5-4:11}}\n",
    ],
    [
        RESOLVE,
        r#"{"matches":[{"package":"example.com/walk","name":"Square"}]}"#,
        "unexpected ResolveTarget results (-want +got):\nwant: {example.com/walk Square {file://$ROOT/work/a.go 4:5-4:11}}\ngot:  {example.com/walk Square { 0:0-0:0}}\n",
    ],
    [
        RESOLVE,
        r#"{"matches":[{"package":"example.com/walk","name":"Square","location":{"uri":"U/a.go","range":SQUARE},"more":1}]}"#,
        "Passed",
    ],
    [
        RESOLVE,
        r#"{"matches":[{"package":"example.com/walk","location":{"uri":"U/a.go","range":SQUARE}},{"name":"b"}]}"#,
        "unexpected ResolveTarget results (-want +got):\nwant: {example.com/walk Square {file://$ROOT/work/a.go 4:5-4:11}}\ngot:  {example.com/walk  {file://$ROOT/work/a.go 4:5-4:11}} { b { 0:0-0:0}}\n",
    ],
    [
        RESOLVE,
        "!no",
        "ResolveTarget(\"example.com/walk.Square\") failed: no\n",
    ],
];

#[test]
fn answers_gopls_does_not_give_about_hierarchies_are_judged_as_upstream_judges_them() {
    let fill = |answer: &str| {
        answer
            .replace("U/", "file://$ROOT/work/")
            .replace("R0", &range_json([0, 0, 0]))
            .replace("FAR", &range_json([99, 0, 0]))
            .replace("TOP", &range_json([12, 5, 8]))
            .replace("BOTTOM", &range_json([16, 5, 11]))
            .replace("SQUARE", &range_json([4, 5, 11]))
            .replace("CIRCLE", &range_json([8, 5, 11]))
    };
    let wrong = misjudged("walk.txt", &ANSWERS, fill);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What the runner reports when a `@resolvetarget` that wants no target
/// gets each answer: Go tells no list from an empty one.
const NOTHING_WANTED: [[&str; 2]; 4] = [
    ["null", "Passed"],
    [r#"{"matches":null}"#, "Passed"],
    [
        r#"{"matches":[]}"#,
        "unexpected ResolveTarget results (-want +got):\nwant: \ngot:  \n",
    ],
    [
        r#"{"matches":[{"name":"n"}]}"#,
        "unexpected ResolveTarget results (-want +got):\nwant: \ngot:  { n { 0:0-0:0}}\n",
    ],
];

#[test]
fn an_empty_list_of_targets_is_not_no_list() {
    let edit = [
        r#"resolvetarget("example.com/walk.Shape.Area", "", tarea)"#,
        r#"resolvetarget("example.com/walk.Shape.Area", "")"#,
    ];
    let asked = r#""target":"example.com/walk.Shape.Area""#;
    for [answer, want] in NOTHING_WANTED {
        let got = reports(swapped_edited("walk.txt", edit, asked, answer));
        assert_eq!(got, want, "{answer}");
    }
}
