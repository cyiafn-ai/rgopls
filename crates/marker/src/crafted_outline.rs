//! Tests of the runner on answers that gopls does not give about
//! symbols, inlay hints, document links and code lenses, made as the
//! tests of `crafted` are.

use crate::crafted::{misjudged, range_json, reports, swapped};

/// The first call in `outline.txt` of each kind.
const SYMBOL: &str = r#""textDocument/documentSymbol""#;
const WORKSPACE: &str = r#""workspace/symbol""#;
const HINT: &str = r#""textDocument/inlayHint""#;
const LINK: &str = r#""textDocument/documentLink""#;
const LENS: &str = r#""textDocument/codeLens""#;

/// The lenses the notes of `p_test.go` want, as a report shows them.
const LENSES: &str = "codelenses: unexpected diff (-want +got):\nwant: {0:0-0:0 run file benchmarks} {4:0-4:0 run test} {6:0-6:0 run benchmark}\ngot:  ";

/// Answers that gopls does not give: the call, the answer, and the start
/// of what the runner then reports. An answer after `!` is the message
/// of an error. `U/` stands for the address of the working directory,
/// `R0` for the range of nothing at the start of a file, `FAR` for a
/// range past its end, and `L4` and `L6` for the starts of two lines.
const ANSWERS: [[&str; 3]; 27] = [
    [SYMBOL, "!no", "DocumentSymbol request failed: no\n"],
    [
        SYMBOL,
        "null",
        "symbol: unexpected output: got:\n\nwant:\n(Gadget).Use",
    ],
    [
        SYMBOL,
        r#"[{"name":"a","location":{}}]"#,
        "fake Editor doesn't support SymbolInformation | symbol: unexpected output: got:\n\nwant:\n",
    ],
    [
        SYMBOL,
        r#"[{"name":"a","location":null},{"name":"b"}]"#,
        "fake Editor doesn't support SymbolInformation | symbol: unexpected output: got:\nb \"\"\n\nwant:\n",
    ],
    [SYMBOL, "[1]", "a document symbol is no object\n"],
    // The lines sort, a detail is quoted, and Go counts the lines a
    // symbol spans without a sign.
    [
        SYMBOL,
        r#"[{"name":"b","detail":"d\"","range":{"start":{"line":3,"character":0},"end":{"line":1,"character":0}},"children":[{"name":"c","children":[{"name":"e"}]},{"name":"f"}]},{"name":"a","range":{"start":{"line":1,"character":0},"end":{"line":2,"character":0}},"children":null}]"#,
        "symbol: unexpected output: got:\na \"\" +1 lines\nb \"d\\\"\" +4294967294 lines\nb.c \"\"\nb.c.e \"\"\nb.f \"\"\n\nwant:\n",
    ],
    [WORKSPACE, "!no", "Symbol(\"Gadget\") failed: no\n"],
    [
        WORKSPACE,
        "null",
        "workspacesymbol does not match @found:\ngot:\n\nwant:\ns.go:3:6-12 Gadget Struct\n",
    ],
    [
        WORKSPACE,
        r#"[{"name":"a"},{"name":"b","kind":27,"location":{"uri":"file:///x/y.go","range":R0}},{"name":"c","kind":26,"location":{"uri":"U/s.go","range":R0}},{"name":"d","kind":1,"location":{"uri":"U/nowhere.go","range":R0}},{"name":"e","kind":-1}]"#,
        "internal error: no mapper for \"nowhere.go\" | workspacesymbol does not match @found:\ngot:\n<invalid location> a SymbolKind(0)\n<external> b SymbolKind(27)\ns.go:1:1 c TypeParameter\nnowhere.go:0:0 d File\n<invalid location> e SymbolKind(-1)\n\nwant:\n",
    ],
    [
        WORKSPACE,
        r#"[{"name":"a","kind":12,"location":{"uri":"U/s.go","range":FAR}}]"#,
        "error formatting location {file://$ROOT/work/s.go 99:0-99:0}: line number 99 out of range 0-13 | workspacesymbol does not match @found:\ngot:\ns.go:0:0 a Function\n\nwant:\n",
    ],
    [HINT, "!no", "no | closing the editor"],
    [
        HINT,
        "null",
        "inlayhints does not match @hinted:\ngot:\npackage outline //@inlayhints(hinted)\n\nfunc scale(width, height int) int { return width * height }\n\nvar area = scale(2, 3)\n\nwant:\n",
    ],
    [
        HINT,
        r#"[{"position":{"line":0,"character":0},"label":[{"value":"a"}],"paddingLeft":true},{"label":[{"value":"b"},{"value":"c"}],"paddingRight":true},{"position":{"line":0,"character":7},"label":[{}],"paddingLeft":false,"paddingRight":true}]"#,
        "inlayhints does not match @hinted:\ngot:\n< a><b >package< > outline //@",
    ],
    [
        HINT,
        r#"[{"position":{"line":0,"character":0},"label":[]}]"#,
        "an inlay hint has no label\n",
    ],
    [
        HINT,
        r#"[{"position":{"line":0,"character":0}}]"#,
        "an inlay hint has no label\n",
    ],
    [
        HINT,
        r#"[{"position":{"line":99,"character":0},"label":[{"value":"a"}]}]"#,
        "ApplyProtocolEdits: line number 99 out of range 0-6\n",
    ],
    [LINK, "!no", "no | closing the editor"],
    [
        LINK,
        "null",
        "documentlink does not match @linked:\ngot:\n\nwant:\nl.go:3:9-16 https://pkg.go.dev/strings\n",
    ],
    [
        LINK,
        r#"[{"range":L4},{"range":R0,"target":null},{"target":"t"},{"range":L4,"target":"u","tooltip":"v"}]"#,
        "4:0-4:0: nil link target | 0:0-0:0: nil link target | documentlink does not match @linked:\ngot:\nl.go:1:1 t\nl.go:5:1 u\n\nwant:\n",
    ],
    [
        LINK,
        r#"[{"range":FAR,"target":"u"}]"#,
        "error formatting location {file://$ROOT/work/l.go 99:0-99:0}: line number 99 out of range 0-7 | documentlink does not match @linked:\ngot:\nl.go:0:0 u\n\nwant:\n",
    ],
    // The last call of the test.
    [LENS, "!no", "no\n"],
    [LENS, "null", LENSES],
    [
        LENS,
        r#"[{"range":L6,"command":{"title":"run benchmark"}},{"range":L4,"command":{"title":"run test","command":"x"}},{"range":R0,"command":{"title":"run file benchmarks"},"data":1}]"#,
        "Passed",
    ],
    [
        LENS,
        r#"[{"range":R0},{"range":R0,"command":null},{"command":{}}]"#,
        "codelenses: unexpected diff (-want +got):\nwant: {0:0-0:0 run file benchmarks} {4:0-4:0 run test} {6:0-6:0 run benchmark}\ngot:  {0:0-0:0 } {0:0-0:0 } {0:0-0:0 }\n",
    ],
    // Lenses of one range sort by title.
    [
        LENS,
        r#"[{"range":L4,"command":{"title":"b"}},{"range":L4,"command":{"title":"a"}},{"range":R0,"command":{"title":"c"}}]"#,
        "codelenses: unexpected diff (-want +got):\nwant: {0:0-0:0 run file benchmarks} {4:0-4:0 run test} {6:0-6:0 run benchmark}\ngot:  {0:0-0:0 c} {4:0-4:0 a} {4:0-4:0 b}\n",
    ],
    [
        LENS,
        r#"[{"range":L4,"command":{"title":"run test"}},{"range":R0,"command":{"title":"run file benchmarks"}}]"#,
        "codelenses: unexpected diff (-want +got):\nwant: {0:0-0:0 run file benchmarks} {4:0-4:0 run test} {6:0-6:0 run benchmark}\ngot:  {0:0-0:0 run file benchmarks} {4:0-4:0 run test}\n",
    ],
    [
        LENS,
        "[]",
        "codelenses: unexpected diff (-want +got):\nwant: {0:0-0:0 run file benchmarks} {4:0-4:0 run test} {6:0-6:0 run benchmark}\ngot:  \n",
    ],
];

#[test]
fn answers_gopls_does_not_give_about_a_file_are_judged_as_upstream_judges_them() {
    let fill = |answer: &str| {
        answer
            .replace("U/", "file://$ROOT/work/")
            .replace("R0", &range_json([0, 0, 0]))
            .replace("FAR", &range_json([99, 0, 0]))
            .replace("L4", &range_json([4, 0, 0]))
            .replace("L6", &range_json([6, 0, 0]))
    };
    let wrong = misjudged("outline.txt", &ANSWERS, fill);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_kind_of_symbol_has_the_name_go_gives_it() {
    let kinds = "SymbolKind(0) File Module Namespace Package Class Method Property Field \
                 Constructor Enum Interface Function Variable Constant String Number Boolean \
                 Array Object Key Null EnumMember Struct Event Operator TypeParameter \
                 SymbolKind(27)";
    let symbols: Vec<String> = (0..=27)
        .map(|kind| format!(r#"{{"name":"k","kind":{kind}}}"#))
        .collect();
    let got = reports(swapped(
        "outline.txt",
        WORKSPACE,
        &format!("[{}]", symbols.join(",")),
    ));
    let want: Vec<String> = kinds
        .split_whitespace()
        .map(|kind| format!("<invalid location> k {kind}\n"))
        .collect();
    let want = want.concat();
    let want = format!("workspacesymbol does not match @found:\ngot:\n{want}\nwant:\n");
    assert!(got.starts_with(&want), "{got}");
}
