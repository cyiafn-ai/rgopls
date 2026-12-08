//! Tests of the runner on answers that gopls does not give about
//! highlights, semantic tokens, signatures, folding ranges and selection
//! ranges, made as the tests of `crafted` are.

use crate::crafted::{refused, reports, swapped};

/// The first call in `ranges.txt` of each kind, and the call for the
/// signature at a place that has none.
const HIGHLIGHT: &str = r#""textDocument/documentHighlight""#;
const TOKEN: &str = r#""textDocument/semanticTokens/range""#;
const SIGNATURE: &str = r#""textDocument/signatureHelp""#;
const NO_SIGNATURE: &str = r#""character":11}}},"id":12}"#;
const FOLD: &str = r#""textDocument/foldingRange""#;
const SELECT: &str = r#""textDocument/selectionRange""#;

/// Answers that gopls does not give: the call, the answer, and the start
/// of what the runner then reports. An answer after `!` is the message
/// of an error. `L5`, `L6` and `L7` stand for the ranges of the three
/// highlights the first marker wants, `R0` for the range of nothing at
/// the start of the file and `FAR` for a range past its end.
const ANSWERS: [[&str; 3]; 40] = [
    [
        HIGHLIGHT,
        r#"[{"range":L7,"kind":2},{"range":L5,"kind":3},{"range":L6,"kind":3}]"#,
        "Passed",
    ],
    [
        HIGHLIGHT,
        "null",
        "DocumentHighlight({5:1-5:6 Write}) mismatch (-want +got):\nwant: {5:1-5:6 Write} {6:1-6:6 Write} {7:9-7:14 Read}\ngot:  \n",
    ],
    [
        HIGHLIGHT,
        r#"[{"range":L5,"kind":3},{"range":L6,"kind":1},{"range":L7},{}]"#,
        "DocumentHighlight({5:1-5:6 Write}) mismatch (-want +got):\nwant: {5:1-5:6 Write} {6:1-6:6 Write} {7:9-7:14 Read}\ngot:  {0:0-0:0 DocumentHighlightKind(0)} {5:1-5:6 Write} {6:1-6:6 Text} {7:9-7:14 DocumentHighlightKind(0)}\n",
    ],
    [
        HIGHLIGHT,
        r#"[{"range":L5,"kind":-1}]"#,
        "DocumentHighlight({5:1-5:6 Write}) mismatch (-want +got):\nwant: {5:1-5:6 Write} {6:1-6:6 Write} {7:9-7:14 Read}\ngot:  {5:1-5:6 DocumentHighlightKind(0)}\n",
    ],
    [HIGHLIGHT, "!no", "no | closing the editor"],
    [TOKEN, r#"{"data":[11,6,5,5,1027]}"#, "Passed"],
    [
        TOKEN,
        "null",
        "the server gave no semantic tokens | closing",
    ],
    [TOKEN, "{}", "got 0 tokens, want 1\n"],
    [TOKEN, r#"{"data":null}"#, "got 0 tokens, want 1\n"],
    [
        TOKEN,
        r#"{"data":[11,6,5,5,1027,0,8,2,12,0]}"#,
        "got 2 tokens, want 1\n",
    ],
    [
        TOKEN,
        r#"{"data":[11,6,5,0,65537]}"#,
        "token type = \"namespace\", want \"variable\" | token mod = \"definition shadowing\", want \"definition readonly number\"\n",
    ],
    [
        TOKEN,
        r#"{"data":[11,6,5,14,4294967295]}"#,
        "token type = \"label\", want \"variable\" | token mod = \"definition readonly defaultLibrary static array bool chan format interface map number pointer signature slice string struct shadowing\", want",
    ],
    [
        TOKEN,
        r#"{"data":[11,6,5,15,0]}"#,
        "tokenType index 15 is out of bounds for SemanticTokensLegend.TokenTypes with length 15 | closing",
    ],
    [
        TOKEN,
        r#"{"data":[11,6,5]}"#,
        "the numbers of the semantic tokens are no groups of five | closing",
    ],
    [
        TOKEN,
        r#"{"data":[11,6,5,5,-1]}"#,
        "a semantic token holds what is no number of 32 bits | closing",
    ],
    [
        TOKEN,
        r#"{"data":[11,6,5,5,"x"]}"#,
        "a semantic token holds what is no number of 32 bits | closing",
    ],
    // Characters add up on a line: 10 and 10 are past the end of the
    // first line, which has 14.
    [
        TOKEN,
        r#"{"data":[0,10,1,5,0,0,10,1,5,0]}"#,
        "invalid line/char in semantic token: column is beyond end of line | closing",
    ],
    // On another line they start again: the second line is empty.
    [
        TOKEN,
        r#"{"data":[0,10,1,5,0,1,0,1,5,0]}"#,
        "got 2 tokens, want 1\n",
    ],
    [
        TOKEN,
        r#"{"data":[0,10,1,5,0,1,1,1,5,0]}"#,
        "invalid line/char in semantic token: column is beyond end of line | closing",
    ],
    // Lines add up: 20 and 20 are past the end of the file.
    [
        TOKEN,
        r#"{"data":[20,0,1,5,0,20,0,1,5,0]}"#,
        "invalid line/char in semantic token: line number 40 out of range 0-30 | closing",
    ],
    // The type is checked after the place.
    [
        TOKEN,
        r#"{"data":[99,0,1,99,0]}"#,
        "invalid line/char in semantic token: line number 99 out of range 0-30 | closing",
    ],
    [TOKEN, "!no", "no | closing the editor"],
    [
        SIGNATURE,
        "null",
        "signatureHelp = [], want exactly 1 signature\n",
    ],
    [
        SIGNATURE,
        r#"{"signatures":[{"label":"a b"},{"label":"c"}],"activeParameter":0}"#,
        "signatureHelp = [a b c], want exactly 1 signature\n",
    ],
    [
        SIGNATURE,
        r#"{"signatures":[{"label":"Join(elems []string, sep string) string"}]}"#,
        "signatureHelp: got active parameter -1, want 0\n",
    ],
    [
        SIGNATURE,
        r#"{"signatures":[{"label":"Join\"","activeParameter":0}],"activeParameter":null}"#,
        "signatureHelp: got label \"Join\\\"\", want \"Join(elems []string, sep string) string\" | signatureHelp: got active parameter -1, want 0\n",
    ],
    [SIGNATURE, "!no", "no | closing the editor"],
    [
        NO_SIGNATURE,
        r#"{"signatures":[{"label":"a"},{"label":"b"}]}"#,
        "signatureHelp = [a b], want 0 signatures\n",
    ],
    [
        NO_SIGNATURE,
        r#"{"signatures":[],"activeParameter":3}"#,
        "Passed",
    ],
    [NO_SIGNATURE, r#"{"signatures":null}"#, "Passed"],
    [FOLD, "!no", "foldingRange failed: no\n"],
    [
        FOLD,
        "null",
        "foldingRange mismatch:\ngot:\npackage ranges //@foldingrange(folded)\n\nimport (\n\t\"fmt\"\n",
    ],
    [
        FOLD,
        r#"[{"startLine":0,"startCharacter":0,"endLine":0,"endCharacter":0,"kind":"a\"b"},{"startLine":0,"startCharacter":7,"endLine":0,"endCharacter":0}]"#,
        "foldingRange mismatch:\ngot:\n<0 kind=\"a\\\"b\"></0></1>package<1 kind=\"\"> ranges //@",
    ],
    [
        FOLD,
        r#"[{"startLine":0,"startCharacter":0,"endLine":0}]"#,
        "a folding range has no endCharacter\n",
    ],
    [
        FOLD,
        r#"[{"startLine":0,"startCharacter":0,"endLine":99,"endCharacter":0}]"#,
        "ApplyProtocolEdits failed: line number 99 out of range 0-16\n",
    ],
    [SELECT, "!no", "SelectionRange failed: no\n"],
    [
        SELECT,
        "null",
        "selectionrange does not match @short:\ngot:\n\nwant:\nRanges 0:\n",
    ],
    [
        SELECT,
        r#"[{"range":R0,"parent":null},{"parent":{"range":R0}}]"#,
        "selectionrange does not match @short:\ngot:\nRanges 0:\n\t0:0-0:0 \"\"\nRanges 1:\n\t0:0-0:0 \"\"\n\t0:0-0:0 \"\"\n\nwant:",
    ],
    [
        SELECT,
        r#"[{"range":{"start":{"line":0,"character":0},"end":{"line":1,"character":0}}}]"#,
        "selectionrange does not match @short:\ngot:\nRanges 0:\n\t0:0-1:0 \"package ranges\\\\n\"\n\nwant:",
    ],
    [SELECT, r#"[{"range":FAR}]"#, "RangeOffsets failed: "],
];

#[test]
fn answers_gopls_does_not_give_about_ranges_are_judged_as_upstream_judges_them() {
    let range = |line: u8, start: u8, end: u8| {
        format!(
            r#"{{"start":{{"line":{line},"character":{start}}},"end":{{"line":{line},"character":{end}}}}}"#
        )
    };
    let mut wrong = Vec::new();
    for [asked, answer, want] in ANSWERS {
        let result = answer
            .replace("L5", &range(5, 1, 6))
            .replace("L6", &range(6, 1, 6))
            .replace("L7", &range(7, 9, 14))
            .replace("R0", &range(0, 0, 0))
            .replace("FAR", &range(99, 0, 0));
        let outcome = answer.strip_prefix('!').map_or_else(
            || swapped("ranges.txt", asked, &result),
            |message| refused("ranges.txt", asked, message),
        );
        let got = reports(outcome);
        if !got.starts_with(want) {
            wrong.push(format!("{answer}\n  got  {got:?}\n  want {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
